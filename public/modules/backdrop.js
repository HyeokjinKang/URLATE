const DARK = "#000";
const FADE_MS = 100;
const LEAVE_MS = 2000;
const BUFFER_RATIO = 1 / 4;
const IDLE = { blur: 30, saturate: 110, scale: 1.3, light: 0.5 };
const LEAVE = { blur: 10, saturate: 100, scale: 1.05, light: 0.3 };

const easeOutQuint = (t) => 1 - (1 - t) ** 5;
const lerp = (a, b, t) => a + (b - a) * t;

/**
 * Blurred album backdrop of the select screen, drawn on the same canvas as the visualizer.
 *
 * The blur runs once per album on a small buffer; frames only copy the finished picture.
 */
export const createBackdrop = (canvas) => {
  const ctx = canvas.getContext("2d", { alpha: false });
  let album = null;
  let request = 0;
  let current = null;
  let previous = null;
  let fadeStart = -1;
  let leaveStart = -1;
  let leaveBuffer = null;
  let dirty = true;

  const createLayer = (width, height) => {
    const layer = document.createElement("canvas");
    layer.width = Math.max(1, Math.round(width));
    layer.height = Math.max(1, Math.round(height));
    return layer;
  };

  const blurAlbum = ({ blur, saturate }) => {
    const buffer = createLayer(window.innerWidth * BUFFER_RATIO, window.innerHeight * BUFFER_RATIO);
    const { width, height } = buffer;
    const cover = Math.max(width / album.naturalWidth, height / album.naturalHeight);
    const sw = width / cover;
    const sh = height / cover;
    const bufferCtx = buffer.getContext("2d");
    bufferCtx.filter = `blur(${blur * BUFFER_RATIO}px) saturate(${saturate}%)`;
    bufferCtx.drawImage(
      album,
      (album.naturalWidth - sw) / 2,
      (album.naturalHeight - sh) / 2,
      sw,
      sh,
      0,
      0,
      width,
      height,
    );
    return buffer;
  };

  const drawScaled = (target, buffer, scale) => {
    const { width, height } = target.canvas;
    const w = width * scale;
    const h = height * scale;
    target.imageSmoothingQuality = "high";
    target.drawImage(buffer, (width - w) / 2, (height - h) / 2, w, h);
  };

  const render = () => {
    const picture = createLayer(canvas.width, canvas.height);
    const pictureCtx = picture.getContext("2d", { alpha: false });
    pictureCtx.fillStyle = DARK;
    pictureCtx.fillRect(0, 0, picture.width, picture.height);
    pictureCtx.globalAlpha = IDLE.light;
    drawScaled(pictureCtx, blurAlbum(IDLE), IDLE.scale);
    return picture;
  };

  const drawLeave = (time) => {
    const p = easeOutQuint(Math.min(1, (time - leaveStart) / LEAVE_MS));
    const { width, height } = canvas;
    const scale = lerp(IDLE.scale, LEAVE.scale, p);
    ctx.fillStyle = DARK;
    ctx.fillRect(0, 0, width, height);
    ctx.globalAlpha = lerp(IDLE.light, 1, p) * LEAVE.light;
    drawScaled(ctx, leaveBuffer, scale);
    ctx.globalAlpha = 1;
    return 1 - p;
  };

  return {
    ctx,

    /** Fade to another album once its image is decoded. */
    async show(src) {
      const id = ++request;
      const image = new Image();
      image.src = src;
      try {
        await image.decode();
      } catch {
        return;
      }
      if (id != request || leaveStart != -1) return;
      album = image;
      previous = current;
      current = render();
      fadeStart = performance.now();
      dirty = true;
    },

    resize(width, height) {
      canvas.width = width;
      canvas.height = height;
      previous = null;
      if (album) current = render();
      dirty = true;
    },

    leave() {
      if (!album) return;
      leaveBuffer = blurAlbum(LEAVE);
      leaveStart = performance.now();
    },

    /** Undo `leave`. */
    stay() {
      leaveStart = -1;
      leaveBuffer = null;
      dirty = true;
    },

    get leaving() {
      return leaveStart != -1;
    },

    get animating() {
      return dirty || leaveStart != -1;
    },

    /**
     * Repaint the backdrop, limited to the top and bottom strips while nothing but the bars moves.
     *
     * Returns the opacity the bars should be drawn with.
     */
    draw(time, stripHeight) {
      if (leaveStart != -1) return drawLeave(time);
      const { width, height } = canvas;
      if (!current) {
        ctx.fillStyle = DARK;
        ctx.fillRect(0, 0, width, height);
        return 1;
      }
      if (dirty) {
        const fade = previous ? Math.min(1, Math.max(0, (time - fadeStart) / FADE_MS)) : 1;
        if (fade < 1) ctx.drawImage(previous, 0, 0);
        ctx.globalAlpha = fade;
        ctx.drawImage(current, 0, 0);
        ctx.globalAlpha = 1;
        if (fade == 1) {
          previous = null;
          dirty = false;
        }
        return 1;
      }
      const strip = Math.min(Math.ceil(stripHeight), height);
      ctx.drawImage(current, 0, 0, width, strip, 0, 0, width, strip);
      ctx.drawImage(current, 0, height - strip, width, strip, 0, height - strip, width, strip);
      return 1;
    },
  };
};
