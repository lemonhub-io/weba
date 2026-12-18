import { spawn, spawnSync } from "node:child_process";
import { accessSync, constants, mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, join, parse, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium, type Browser, type Page } from "playwright-core";

type Probe = {
  finite: number;
  infinite: boolean;
  gsap: number | null;
  meta: number | null;
  videos: number;
  videoSec: number | null;
  slides: number;
};

type Job = {
  input: string;
  out: string;
  sec: number | null;
  fps: number;
  width: number;
  height: number;
  method: string;
  hold: number;
  json: boolean;
};

class Fail extends Error {
  code: number;
  constructor(message: string, code = 1) {
    super(message);
    this.code = code;
  }
}

const CLOCK = `(() => {
  if (window.__webaSeek) return;
  const nativeNow = performance.now.bind(performance);
  const nativeDateNow = Date.now.bind(Date);
  const origin = nativeDateNow() - nativeNow();
  let virtual = 0;
  const rafs = new Map();
  let rafSeq = 1;
  const timers = [];
  let timerSeq = 1;
  const seen = new Map();
  performance.now = () => virtual;
  Date.now = () => origin + virtual;
  const NativeDate = Date;
  function MockDate(...args) {
    if (!new.target) return new NativeDate(origin + virtual).toString();
    if (args.length === 0) return new NativeDate(origin + virtual);
    return new NativeDate(...args);
  }
  MockDate.now = Date.now;
  MockDate.parse = NativeDate.parse;
  MockDate.UTC = NativeDate.UTC;
  MockDate.prototype = NativeDate.prototype;
  window.Date = MockDate;
  window.requestAnimationFrame = (cb) => {
    const id = rafSeq++;
    rafs.set(id, cb);
    return id;
  };
  window.cancelAnimationFrame = (id) => rafs.delete(id);
  function arm(cb, delay, args, interval) {
    const id = timerSeq++;
    timers.push({ id, cb, args, at: virtual + Math.max(0, Number(delay) || 0), interval });
    return id;
  }
  window.setTimeout = (cb, delay, ...args) => arm(cb, delay, args, 0);
  window.setInterval = (cb, delay, ...args) => arm(cb, delay, args, Math.max(1, Number(delay) || 1));
  const clear = (id) => {
    const index = timers.findIndex((timer) => timer.id === id);
    if (index >= 0) timers.splice(index, 1);
  };
  window.clearTimeout = clear;
  window.clearInterval = clear;
  window.__webaSeek = (ms) => {
    const target = Math.max(virtual, Number(ms) || 0);
    let guard = 0;
    while (guard++ < 20000) {
      let next = null;
      for (const timer of timers) {
        if (timer.at <= target && (!next || timer.at < next.at)) next = timer;
      }
      if (!next) break;
      virtual = next.at;
      if (next.interval) next.at = virtual + next.interval;
      else timers.splice(timers.indexOf(next), 1);
      try { next.cb(...next.args); } catch {}
    }
    virtual = target;
    const batch = [...rafs.entries()];
    rafs.clear();
    for (const [, cb] of batch) {
      try { cb(virtual); } catch {}
    }
    for (const anim of document.getAnimations?.() || []) {
      if (!seen.has(anim)) seen.set(anim, target);
      try {
        anim.pause();
        anim.currentTime = target - seen.get(anim);
      } catch {}
    }
  };
})();`;

function exists(path: string): boolean {
  try {
    accessSync(path, constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

function newest(root: string, prefix: string): string[] {
  try {
    return readdirSync(root)
      .filter((name) => name.startsWith(prefix))
      .sort()
      .reverse()
      .map((name) => join(root, name));
  } catch {
    return [];
  }
}

function findChrome(): string {
  if (process.env.WEBA_CHROME && exists(process.env.WEBA_CHROME)) return process.env.WEBA_CHROME;
  for (const dir of newest(join(homedir(), ".cache/ms-playwright"), "chromium-")) {
    const bin = join(dir, "chrome-linux64/chrome");
    if (exists(bin)) return bin;
  }
  for (const bin of ["/usr/bin/google-chrome", "/usr/bin/google-chrome-stable", "/usr/bin/chromium", "/usr/bin/chromium-browser"]) {
    if (exists(bin)) return bin;
  }
  throw new Fail("找不到 Chrome 设置 WEBA_CHROME");
}

type FF = { bin: string; kind: "h264" | "vp8" };

function ffmpegKind(bin: string): FF["kind"] | null {
  const out = spawnSync(bin, ["-hide_banner", "-encoders"], { encoding: "utf8" });
  if (out.error) return null;
  const text = `${out.stdout ?? ""}\n${out.stderr ?? ""}`;
  if (text.includes("libx264")) return "h264";
  if (text.includes("libvpx")) return "vp8";
  return null;
}

function findFfmpeg(): FF {
  const candidates: string[] = [];
  if (process.env.WEBA_FFMPEG) candidates.push(process.env.WEBA_FFMPEG);
  candidates.push("ffmpeg");
  for (const dir of newest(join(homedir(), ".cache/ms-playwright"), "ffmpeg-")) {
    candidates.push(join(dir, "ffmpeg-linux"));
  }
  let vp8: FF | null = null;
  for (const bin of candidates) {
    const kind = ffmpegKind(bin);
    if (kind === "h264") return { bin, kind };
    if (kind === "vp8" && !vp8) vp8 = { bin, kind };
  }
  if (vp8) return vp8;
  throw new Fail("找不到能编码的 ffmpeg 设置 WEBA_FFMPEG");
}

function fitOut(out: string, kind: FF["kind"]): string {
  if (kind === "h264") return out;
  if (out.toLowerCase().endsWith(".webm")) return out;
  return out.replace(/\.[^.]+$/, "") + ".webm";
}

function codecArgs(kind: FF["kind"]): string[] {
  if (kind === "h264") {
    return ["-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p", "-movflags", "+faststart"];
  }
  return ["-c:v", "libvpx", "-b:v", "2M", "-pix_fmt", "yuv420p", "-f", "webm"];
}

function parseArgs(argv: string[]): Job {
  let input = "";
  let out = "";
  let sec: number | null = null;
  let fps = 30;
  let width = 1920;
  let height = 1080;
  let method = "auto";
  let hold = 2;
  let json = false;
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    const take = (flag: string) => {
      const value = argv[++i];
      if (!value) throw new Fail(`${flag} 缺少参数`, 2);
      return value;
    };
    if (arg === "--json") json = true;
    else if (arg === "--input") input = take("--input");
    else if (arg === "--out") out = take("--out");
    else if (arg === "--sec") sec = Number(take("--sec"));
    else if (arg === "--fps") fps = Number(take("--fps"));
    else if (arg === "--size") {
      const matched = /^(\d+)[xX×*](\d+)$/.exec(take("--size"));
      if (!matched) throw new Fail("--size 写成 1920x1080", 2);
      width = Number(matched[1]);
      height = Number(matched[2]);
    } else if (arg === "--method") method = take("--method");
    else if (arg === "--hold") hold = Number(take("--hold"));
    else if (!arg.startsWith("-") && !input) input = arg;
    else throw new Fail(`未知参数 ${arg}`, 2);
  }
  if (!input) throw new Fail("video 需要一个 HTML 文件或网址", 2);
  if (!["auto", "virtual", "realtime", "slides"].includes(method)) throw new Fail("method 只能是 auto virtual realtime slides", 2);
  if (!Number.isFinite(fps) || fps < 1 || fps > 60) throw new Fail("--fps 要在 1 到 60", 2);
  if (width < 16 || height < 16 || width > 3840 || height > 2160) throw new Fail("--size 超出范围", 2);
  if (width % 2 || height % 2) throw new Fail("--size 宽高都要是偶数", 2);
  if (sec != null && (!Number.isFinite(sec) || sec <= 0 || sec > 600)) throw new Fail("--sec 要在 0 到 600 秒", 2);
  if (!Number.isFinite(hold) || hold <= 0 || hold > 60) throw new Fail("--hold 要在 0 到 60 秒", 2);
  fps = Math.round(fps);
  if (!out) {
    out = /^https?:\/\//.test(input)
      ? resolve("weba-video.mp4")
      : join(parse(resolve(input)).dir, `${parse(resolve(input)).name}.mp4`);
  } else {
    out = resolve(out);
  }
  return { input, out, sec, fps, width, height, method, hold, json };
}

function toUrl(input: string): string {
  if (/^(https?|file):\/\//.test(input)) return input;
  const path = resolve(input);
  if (!existsFile(path)) throw new Fail(`文件不存在 ${path}`);
  return pathToFileURL(path).href;
}

function existsFile(path: string): boolean {
  try {
    accessSync(path, constants.R_OK);
    return true;
  } catch {
    return false;
  }
}

async function readProbe(page: Page): Promise<Probe> {
  return page.evaluate(() => {
    let finite = 0;
    let infinite = false;
    for (const anim of document.getAnimations()) {
      const end = anim.effect?.getComputedTiming?.().endTime;
      if (typeof end !== "number") continue;
      if (!Number.isFinite(end)) infinite = true;
      else if (end > finite) finite = end;
    }
    let gsap: number | null = null;
    const timeline = (window as unknown as { gsap?: { globalTimeline?: { totalDuration?: () => number } } }).gsap;
    const duration = timeline?.globalTimeline?.totalDuration?.();
    if (typeof duration === "number" && Number.isFinite(duration) && duration > 0) gsap = duration * 1000;
    const raw = document.querySelector('meta[name="weba-duration"]')?.getAttribute("content");
    const metaNum = raw == null ? NaN : Number.parseFloat(raw);
    let videoSec = 0;
    let videos = 0;
    for (const video of document.querySelectorAll("video")) {
      videos += 1;
      if (Number.isFinite(video.duration) && video.duration > videoSec) videoSec = video.duration;
    }
    return {
      finite,
      infinite,
      gsap,
      meta: Number.isFinite(metaNum) ? metaNum * 1000 : null,
      videos,
      videoSec: videoSec > 0 ? videoSec : null,
      slides: document.querySelectorAll(".slide, [data-slide]").length,
    };
  });
}

function detectMs(probe: Probe): number | null {
  const found: number[] = [];
  if (probe.meta != null) found.push(probe.meta);
  if (probe.gsap != null) found.push(probe.gsap);
  if (probe.finite >= 200) found.push(probe.finite);
  if (probe.videoSec != null) found.push(probe.videoSec * 1000);
  if (!found.length) return null;
  return Math.max(...found);
}

function choose(job: Job, probe: Probe): { method: string; sec: number } {
  const detected = detectMs(probe);
  const secOf = (fallback: number | null, allowLong: boolean) => {
    const sec = job.sec ?? (fallback == null ? null : fallback / 1000);
    if (sec == null) throw new Fail("看不出时长 加 --sec");
    if (!allowLong && job.sec == null && sec > 120) throw new Fail(`探测到 ${sec.toFixed(1)} 秒 超过 120 加 --sec 确认`);
    return sec;
  };
  if (job.method === "slides") return { method: "slides", sec: 0 };
  if (job.method === "realtime") return { method: "realtime", sec: secOf(detected, true) };
  if (job.method === "virtual") return { method: "virtual", sec: secOf(detected, true) };
  if (probe.videos > 0) return { method: "realtime", sec: secOf(detected, false) };
  if (job.sec != null || detected != null) return { method: "virtual", sec: secOf(detected, false) };
  if (probe.slides >= 2) return { method: "slides", sec: 0 };
  throw new Fail("看不出时长 加 --sec 或 --method slides");
}

async function openPage(browser: Browser, job: Job, url: string, clock: boolean): Promise<Page> {
  const page = await browser.newPage({
    viewport: { width: job.width, height: job.height },
    deviceScaleFactor: 1,
  });
  await page.emulateMedia({ reducedMotion: "no-preference" });
  if (clock) await page.addInitScript(CLOCK);
  await page.goto(url, { waitUntil: "load", timeout: 30000 });
  page.setDefaultTimeout(4000);
  await page.evaluate(() => document.fonts?.ready).catch(() => undefined);
  page.setDefaultTimeout(30000);
  return page;
}

function startEncoder(ff: FF, fps: number, out: string) {
  mkdirSync(dirname(out), { recursive: true });
  const child = spawn(ff.bin, [
    "-y",
    "-loglevel",
    "error",
    "-f",
    "image2pipe",
    "-vcodec",
    "mjpeg",
    "-framerate",
    String(fps),
    "-i",
    "pipe:0",
    "-an",
    ...codecArgs(ff.kind),
    out,
  ], { stdio: ["pipe", "ignore", "pipe"] });
  let err = "";
  let failed: Error | null = null;
  child.stderr?.on("data", (chunk) => {
    err += chunk.toString();
  });
  child.on("error", (error) => {
    failed = error;
  });
  child.stdin.on("error", () => undefined);
  child.on("close", (code) => {
    if (code !== 0) failed = new Fail(`ffmpeg 失败 ${err.trim()}`);
  });
  return {
    async write(frame: Buffer) {
      if (failed || child.exitCode != null) throw failed ?? new Fail(`ffmpeg 失败 ${err.trim()}`);
      await new Promise<void>((resolve, reject) => {
        const done = () => {
          child.stdin.off("drain", onDrain);
          child.off("close", onClose);
          resolve();
        };
        const onDrain = () => done();
        const onClose = () => {
          child.stdin.off("drain", onDrain);
          reject(failed ?? new Fail(`ffmpeg 失败 ${err.trim()}`));
        };
        child.stdin.once("drain", onDrain);
        child.once("close", onClose);
        if (child.stdin.write(frame)) done();
      });
    },
    finish() {
      return new Promise<void>((resolve, reject) => {
        if (child.exitCode != null) {
          if (child.exitCode === 0) resolve();
          else reject(failed ?? new Fail(`ffmpeg 失败 ${err.trim()}`));
          return;
        }
        child.on("close", (code) => {
          if (code === 0) resolve();
          else reject(failed ?? new Fail(`ffmpeg 失败 ${err.trim()}`));
        });
        child.stdin.end();
      });
    },
  };
}

async function shoot(page: Page, job: Job): Promise<Buffer> {
  return page.screenshot({ type: "jpeg", quality: 82, clip: { x: 0, y: 0, width: job.width, height: job.height } });
}

async function recordFrames(page: Page, ff: FF, job: Job, sec: number, virtual: boolean) {
  const encoder = startEncoder(ff, job.fps, job.out);
  const frames = Math.max(1, Math.round(sec * job.fps));
  if (virtual) await page.evaluate(() => (window as unknown as { __webaSeek: (ms: number) => void }).__webaSeek(0));
  const started = Date.now();
  for (let index = 0; index < frames; index++) {
    if (virtual) {
      const ms = (index * 1000) / job.fps;
      await page.evaluate((time) => (window as unknown as { __webaSeek: (ms: number) => void }).__webaSeek(time), ms);
    } else {
      const due = started + (index * 1000) / job.fps;
      const wait = due - Date.now();
      if (wait > 0) await new Promise((resolve) => setTimeout(resolve, wait));
    }
    await encoder.write(await shoot(page, job));
  }
  await encoder.finish();
  return frames;
}

async function recordSlides(page: Page, ff: FF, job: Job) {
  const count = await page.evaluate(() => {
    const all = [...document.querySelectorAll(".slide, [data-slide]")];
    const nodes = all.filter((node) => !all.some((other) => other !== node && other.contains(node)));
    nodes.forEach((node, index) => {
      const on = index === 0;
      node.classList.toggle("active", on);
      node.setAttribute("data-weba-slide", String(index));
    });
    return nodes.length;
  });
  if (count < 1) throw new Fail("没有找到幻灯片");
  if (count > 200) throw new Fail("幻灯片太多");
  const dir = join(tmpdir(), `weba-slides-${process.pid}`);
  mkdirSync(dir, { recursive: true });
  const files: string[] = [];
  for (let index = 0; index < count; index++) {
    await page.evaluate((current) => {
      for (const node of document.querySelectorAll("[data-weba-slide]")) {
        const on = node.getAttribute("data-weba-slide") === String(current);
        node.classList.toggle("active", on);
        const el = node as HTMLElement;
        el.style.setProperty("visibility", on ? "visible" : "hidden", "important");
        el.style.setProperty("opacity", on ? "1" : "0", "important");
      }
    }, index);
    const file = join(dir, `s${String(index).padStart(3, "0")}.jpg`);
    writeFileSync(file, await shoot(page, job));
    files.push(file);
  }
  const list = join(dir, "list.txt");
  const lines = ["ffconcat version 1.0"];
  for (const file of files) lines.push(`file '${file}'`, `duration ${job.hold}`);
  lines.push(`file '${files[files.length - 1]}'`);
  writeFileSync(list, lines.join("\n"));
  mkdirSync(dirname(job.out), { recursive: true });
  await new Promise<void>((resolvePromise, reject) => {
    const child = spawn(ff.bin, [
      "-y",
      "-loglevel",
      "error",
      "-f",
      "concat",
      "-safe",
      "0",
      "-i",
      list,
      "-vsync",
      "vfr",
      ...codecArgs(ff.kind),
      job.out,
    ], { stdio: ["ignore", "ignore", "pipe"] });
    let err = "";
    child.stderr.on("data", (chunk) => {
      err += chunk.toString();
    });
    child.on("close", (code) => {
      if (code === 0) resolvePromise();
      else reject(new Fail(`ffmpeg 失败 ${err.trim()}`));
    });
  });
  return count;
}

function report(job: Job, method: string, sec: number, frames: number) {
  const payload = {
    ok: true,
    cmd: "video",
    method,
    file: job.out,
    sec: Number(sec.toFixed(3)),
    fps: job.fps,
    width: job.width,
    height: job.height,
    frames,
    hold: method === "slides" ? job.hold : undefined,
  };
  if (job.json) {
    console.log(JSON.stringify(payload));
    return;
  }
  if (method === "slides") console.log(`${job.out}  slides  ${frames}页  ${job.hold}秒`);
  else console.log(`${job.out}  ${method}  ${sec.toFixed(1)}秒  ${job.fps}fps  ${job.width}x${job.height}`);
}

async function main() {
  const job = parseArgs(process.argv.slice(2));
  const ff = findFfmpeg();
  job.out = fitOut(job.out, ff.kind);
  const url = toUrl(job.input);
  const browser = await chromium.launch({
    executablePath: findChrome(),
    headless: true,
    args: [
      "--no-sandbox",
      "--disable-dev-shm-usage",
      "--hide-scrollbars",
      "--allow-file-access-from-files",
      "--autoplay-policy=no-user-gesture-required",
      "--force-device-scale-factor=1",
    ],
  });
  try {
    const probePage = await openPage(browser, job, url, false);
    const probe = await readProbe(probePage);
    const plan = choose(job, probe);
    await probePage.close();
    if (plan.method === "slides") {
      const page = await openPage(browser, job, url, false);
      const frames = await recordSlides(page, ff, job);
      report(job, "slides", frames * job.hold, frames);
      return;
    }
    const page = await openPage(browser, job, url, plan.method === "virtual");
    const frames = await recordFrames(page, ff, job, plan.sec, plan.method === "virtual");
    report(job, plan.method, plan.sec, frames);
  } finally {
    await browser.close();
  }
}

main().catch((err: unknown) => {
  const fail = err instanceof Fail ? err : new Fail(err instanceof Error ? err.message : String(err));
  if (process.argv.includes("--json")) console.log(JSON.stringify({ ok: false, cmd: "video", error: fail.message }));
  else console.error(fail.message);
  process.exit(fail.code);
});
