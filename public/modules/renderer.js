/**
 * renderer.js
 * Canvas drawing for the game.
 */
import { Config, JudgeSkin, KeyInputColors, DiffColors, TimingColors, ChangeColors } from "./constants.js";
import {
  getSin,
  getCos,
  hexadecimal,
  easeInQuad,
  easeOutCubic,
  easeOutQuad,
  easeOutQuart,
  easeOutExpo,
  easeOutSine,
  numberWithCommas,
  isOffscreen,
} from "./utils.js";

const roundLabel = (value) => Math.round(value * 100) / 100;

/** Takes the data and renders it into the canvas context. */
export default class Renderer {
  /**
   * @param {CanvasRenderingContext2D} ctx
   * @param {object} layout - { canvasW, canvasH, cursorZoom? }
   * @param {object} skin - skin data
   */
  constructor(ctx, layout, skin) {
    this.ctx = ctx;
    this.canvasW = layout.canvasW;
    this.canvasH = layout.canvasH;
    this.cursorZoom = layout.cursorZoom ?? 1;
    this.skin = skin;

    // Render caches
    this.cache = {
      bulletPath: null,
      lastCacheW: 0,
      gradient: new Map(), // skinPart -> Map(size -> gradient)
      finalEffect: new Map(),
      comboAlert: null,
      cursor: new Map(),
      judgeWidths: new Map(),
    };

    // Animation state
    this.animState = {
      score: { current: 0, start: 0, target: 0, startTime: 0 },
      combo: { value: 0, startTime: 0 },
      systemInfo: {
        speed: { value: null, direction: 0, startTime: 0 },
        bpm: { value: null, direction: 0, startTime: 0 },
      },
    };

    this.cacheConfig();
  }

  /** Helper: game coordinates -> canvas coordinates. */
  #getPos(x, y) {
    return {
      cx: ~~((this.canvasW / 200) * (x + 100)),
      cy: ~~((this.canvasH / 200) * (y + 100)),
    };
  }

  /** Helper: read the skin data (gradient or colour) and set fillStyle or strokeStyle.
   * Gradients are cached fully opaque, and opacity is applied through ctx.globalAlpha.
   */
  #applyStyle(skinPart, x, y, size, opacity, isStroke = false, ctx = this.ctx) {
    const { canvasW } = this;
    let style;
    if (skinPart.type === "gradient") {
      let sizeMap = this.cache.gradient.get(skinPart);
      if (!sizeMap) {
        sizeMap = new Map();
        this.cache.gradient.set(skinPart, sizeMap);
      }
      style = sizeMap.get(size);
      if (!style) {
        // A cached gradient is built relative to (x, y) as the origin (usually 0, 0)
        style = ctx.createLinearGradient(x - size, y - size, x + size, y + size);
        for (let s = 0; s < skinPart.stops.length; s++) {
          style.addColorStop(skinPart.stops[s].percentage / 100, skinPart.stops[s].color);
        }
        sizeMap.set(size, style);
      }
      // For a gradient the caller normally handles opacity through globalAlpha;
      // setting it here works too, but globalAlpha accumulates.
    } else {
      style = hexadecimal(skinPart.color, opacity);
    }

    if (isStroke) {
      ctx.lineWidth = ~~((canvasW / 1000) * skinPart.width);
      ctx.strokeStyle = style;
    } else ctx.fillStyle = style;
  }

  /** Called when the canvas size changed.
   * @param {object} layout - { canvasW, canvasH }
   */
  setSize(layout) {
    this.canvasW = layout.canvasW;
    this.canvasH = layout.canvasH;

    if (this.canvasW !== this.cache.lastCacheW) {
      this.cache.bulletPath = null;
      this.cache.gradient.clear();
    }
    this.cache.finalEffect.clear();
    this.cache.comboAlert = null;
    this.cache.cursor.clear();
    this.cache.judgeWidths.clear();

    this.cacheConfig();
  }

  /** Store the config values that depend on the canvas size. */
  cacheConfig() {
    const refX = this.canvasW / 1000;
    const refY = this.canvasH / 1000;
    const _F = "Montserrat, Pretendard Variable";
    this.CONFIG = {
      UI: {
        DEFAULT_FONT_SIZE: Math.round(refY * Config.UI.DEFAULT_FONT_SIZE),
        DEBUG_TEXT_LINE_WIDTH: Math.round(refX * Config.UI.DEBUG_TEXT_LINE_WIDTH),
        SCORE_PANEL: {
          X_BASE: Math.round(refX * Config.UI.SCORE_PANEL.X_BASE),
          Y_BASE: Math.round(refY * Config.UI.SCORE_PANEL.Y_BASE),
          SIZE: Math.round(refY * Config.UI.SCORE_PANEL.SIZE),
          PADDING: Math.round(refX * Config.UI.SCORE_PANEL.PADDING),
          MARGIN: Math.round(refX * Config.UI.SCORE_PANEL.MARGIN),
          BORDER: Math.round(refX * Config.UI.SCORE_PANEL.BORDER),
          FONT_SIZE: Math.round(refY * Config.UI.SCORE_PANEL.FONT_SIZE),
        },
      },
      CURSOR: {
        SIZE: Math.round(refX * Config.CURSOR.SIZE * this.cursorZoom),
        ANIM_SIZE_ADDER: Math.round(refX * Config.CURSOR.ANIM_SIZE_ADDER),
      },
      NOTE: {
        WIDTH: Math.round(refX * Config.NOTE.WIDTH),
      },
      NOTE_CLICK_EFFECT: {
        SIZE: Math.round(refX * Config.NOTE_CLICK_EFFECT.SIZE),
        LINE_WIDTH: Math.round(refX * Config.NOTE_CLICK_EFFECT.LINE_WIDTH),
      },
      EXPLODE_EFFECT: {
        SIZE: Math.round(refX * Config.EXPLODE_EFFECT.SIZE),
      },
      FINAL_EFFECT: {
        BACKGROUND: {
          FONT_SIZE: Math.round(refY * Config.FINAL_EFFECT.BACKGROUND.FONT_SIZE),
          START_X: Math.round(refX * Config.FINAL_EFFECT.BACKGROUND.START_X),
          FINAL_X: Math.round(refX * Config.FINAL_EFFECT.BACKGROUND.FINAL_X),
          Y: Math.round(refY * Config.FINAL_EFFECT.BACKGROUND.Y),
        },
        MAIN: {
          LINE_WIDTH: Math.round(refX * Config.FINAL_EFFECT.MAIN.LINE_WIDTH),
          FONT_SIZE_START: Math.round(refY * Config.FINAL_EFFECT.MAIN.FONT_SIZE_START),
          FONT_SIZE_END: Math.round(refY * Config.FINAL_EFFECT.MAIN.FONT_SIZE_END),
        },
        OUTLINE: {
          LINE_WIDTH: Math.round(refX * Config.FINAL_EFFECT.OUTLINE.LINE_WIDTH),
          FONT_SIZE_START: Math.round(refY * Config.FINAL_EFFECT.OUTLINE.FONT_SIZE_START),
          FONT_SIZE_END: Math.round(refY * Config.FINAL_EFFECT.OUTLINE.FONT_SIZE_END),
        },
      },
    };

    const defaultSize = this.CONFIG.UI.DEFAULT_FONT_SIZE;
    const scorePanelSize = this.CONFIG.UI.SCORE_PANEL.FONT_SIZE;
    const judgeSize = ~~(this.canvasH / 30);
    const judgeTimingSize = Math.max(8, Math.round(judgeSize * Config.JUDGE_EFFECT.TIMING.SIZE));
    this.CONFIG.JUDGE_EFFECT = { SIZE: judgeSize, TIMING_SIZE: judgeTimingSize };
    const systemInfoSize = ~~(this.canvasH / 60);
    const systemInfoValueSize = Math.round(this.canvasH / 54);
    const statValueSize = Math.round(this.canvasH / 45);
    const statLabelSize = Math.max(9, Math.round(this.canvasH / 90));
    this.CONFIG.SYSTEM_INFO = {
      SIZE: systemInfoValueSize,
      VALUE_SIZE: statValueSize,
      LABEL_SIZE: statLabelSize,
      MARGIN: Math.round(this.canvasH / 45),
    };
    this.FONT = {
      debug: `600 ${defaultSize}px ${_F}`,
      judge: `${Config.JUDGE_EFFECT.FONT_WEIGHT} ${judgeSize}px ${_F}`,
      judgeTiming: `700 ${judgeTimingSize}px ${_F}`,
      keyInput: `600 ${defaultSize}px ${_F}`,
      scorePanel: `700 ${scorePanelSize}px ${_F}`,
      combo: [400, 500, 600].map((weight) => `${weight} ${defaultSize}px ${_F}`),
      systemInfo: `600 ${systemInfoSize}px ${_F}`,
      systemInfoValue: `700 ${systemInfoValueSize}px ${_F}`,
      systemInfoUnit: `400 ${systemInfoValueSize}px ${_F}`,
      statValue: `700 ${statValueSize}px ${_F}`,
      statLabel: `500 ${statLabelSize}px ${_F}`,
    };
  }

  /** Reset the score panel animation state. */
  initialize() {
    this.animState = {
      score: { current: 0, start: 0, target: 0, startTime: 0 },
      combo: { value: 0, startTime: 0 },
      systemInfo: {
        speed: { value: null, direction: 0, startTime: 0 },
        bpm: { value: null, direction: 0, startTime: 0 },
      },
    };
  }

  /**
   * Draw outlined text. The styles must already be set.
   * @param {string} text
   * @param {number} x
   * @param {number} y
   */
  outlinedText(text, x, y) {
    this.ctx.strokeText(text, x, y);
    this.ctx.fillText(text, x, y);
  }

  /**
   * Draw a note.
   * @param {object} note - { x, y, value, direction, debugIndex? }
   * @param {object} state - { globalAlpha, progress, tailProgress, endProgress, isGrabbed, isSelected? }
   */
  note(note, state) {
    const { ctx, skin } = this;
    const { x, y, value: type, direction } = note;
    const { globalAlpha, progress, tailProgress, endProgress, isGrabbed, isSelected } = state;

    if (type !== 2 && progress >= 130) return;
    if (type === 2 && endProgress >= 130) return;

    const { cx, cy } = this.#getPos(x, y);
    const safeP = Math.max(progress, 0);
    let w = this.CONFIG.NOTE.WIDTH;

    let opacityVal = 100;
    if (type !== 2 && safeP >= 100) {
      opacityVal = Math.max(130 - safeP, 0) * (10 / 3);
    } else if (type === 2) {
      if (safeP >= 100 && tailProgress >= 100 && isGrabbed) {
        opacityVal = Math.max(130 - endProgress, 0) * (10 / 3);
      } else if (safeP >= 100 && !isGrabbed) {
        opacityVal = Math.max(130 - safeP, 0) * (10 / 3);
      }
    }
    const noteSkin = skin.note[type] || skin.note[0];

    ctx.save();
    ctx.translate(cx, cy);
    ctx.globalAlpha = (opacityVal / 100) * globalAlpha;

    if (isSelected) {
      ctx.beginPath();
      ctx.font = this.FONT.debug;
      ctx.fillStyle = "#000";
      ctx.strokeStyle = "#fff";
      ctx.textAlign = "center";
      ctx.lineWidth = ~~this.CONFIG.UI.DEBUG_TEXT_LINE_WIDTH;

      const textY = ~~(1.2 * w);

      if (note.debugIndex !== undefined) {
        ctx.textBaseline = "bottom";
        this.outlinedText(`Note_${note.debugIndex}`, 0, -textY);
      }
      ctx.textBaseline = "top";
      this.outlinedText(`(X: ${roundLabel(x)}, Y: ${roundLabel(y)})`, 0, textY);

      ctx.fillStyle = "#ebd534";
      ctx.strokeStyle = "#ebd534";
    } else {
      // Pass opacity 100 so the cached gradient can be reused; globalAlpha does the fading
      this.#applyStyle(noteSkin, 0, 0, w, 100, false);
      this.#applyStyle(noteSkin.indicator, 0, 0, w, 100, true);
    }

    // Type 0: Circle Note
    if (type === 0) {
      // Timing indicator
      ctx.beginPath();
      ctx.arc(0, 0, w, 1.5 * Math.PI, 1.5 * Math.PI + (safeP / 50) * Math.PI);
      ctx.stroke();

      ctx.beginPath();
      ctx.arc(0, 0, (w / 100) * safeP, 0, 2 * Math.PI);
      ctx.fill();
      if (noteSkin.outline) {
        this.#applyStyle(noteSkin.outline, 0, 0, w, 100, true);
        ctx.stroke();
      }

      ctx.beginPath();
      ctx.globalAlpha *= (0.2 * Math.min(safeP * 2, 100)) / 100;
      ctx.fillStyle = ctx.strokeStyle;
      ctx.arc(0, 0, w, 0, 2 * Math.PI);
      ctx.fill();
    }

    // Type 1: Arrow Note (flick)
    else if (type === 1) {
      w = w * 0.9;

      // Animation stages: progress within 0-20, 20-80 and 80-100
      const p1 = safeP <= 20 ? safeP * 5 : 100;
      const p2 = safeP > 20 ? Math.min((safeP - 20) * 1.66, 100) : 0;
      const p3 = safeP > 80 ? Math.min((safeP - 80) * 5, 100) : 0;

      const { PI_5, COS_36, SIN_36 } = Config.MATH;

      // Flip the canvas by direction
      ctx.save();
      ctx.scale(direction, direction);

      ctx.beginPath();

      // Wing tip, which is also where the arc meets
      const tipX = w * COS_36;
      const tipY = -w * SIN_36;
      const tailY = -1.5 * w; // the sharp end

      // [Path 1] Tail(0, tailY) -> Right Tip(tipX, tipY)
      const dx1 = tipX;
      const dy1 = tipY - tailY;

      ctx.moveTo(0, tailY);
      ctx.lineTo((dx1 / 100) * p1, tailY + (dy1 / 100) * p1);

      // [Path 2] Arc (clockwise)
      if (p2 > 0) {
        const arcLen = ((PI_5 * 7) / 100) * p2;
        ctx.arc(0, 0, w, -PI_5, -PI_5 + arcLen);
      }

      // [Path 3] Left Tip(-tipX, tipY) -> Tail(0, tailY)
      if (p3 > 0) {
        const dx3 = tipX;
        const dy3 = tailY - tipY;

        ctx.lineTo(-tipX + (dx3 / 100) * p3, tipY + (dy3 / 100) * p3);
      }
      ctx.stroke();

      ctx.beginPath();
      ctx.moveTo(0, -1.5 * (w / 100) * safeP); // centre axis
      ctx.arc(0, 0, (w / 100) * safeP, -PI_5, PI_5 * 6);
      ctx.lineTo(0, -1.5 * (w / 100) * safeP);
      ctx.fill();
      if (noteSkin.outline) {
        this.#applyStyle(noteSkin.outline, 0, 0, w, 100, true);
        ctx.stroke();
      }

      ctx.beginPath();
      ctx.globalAlpha *= (0.2 * Math.min(safeP * 2, 100)) / 100;
      ctx.fillStyle = ctx.strokeStyle;
      ctx.moveTo(0, -1.5 * w);
      ctx.arc(0, 0, w, -PI_5, PI_5 * 6);
      ctx.lineTo(0, -1.5 * w);
      ctx.fill();

      ctx.restore();
    }

    // Type 2: Hold Note
    else if (type === 2) {
      ctx.beginPath();
      if (safeP <= 100) {
        // growing
        ctx.arc(0, 0, w, 1.5 * Math.PI, 1.5 * Math.PI + (safeP / 50) * Math.PI);
        ctx.lineTo(0, 0);
        ctx.fill();
        ctx.beginPath();
        ctx.arc(0, 0, w, 1.5 * Math.PI, 1.5 * Math.PI + (safeP / 50) * Math.PI);
        ctx.stroke();
      } else if (!isGrabbed) {
        // missed
        ctx.arc(0, 0, w, 0, 2 * Math.PI);
        ctx.fill();
        ctx.stroke();
      } else if (tailProgress <= 100) {
        // held
        ctx.arc(0, 0, w, 1.5 * Math.PI + (tailProgress / 50) * Math.PI, 1.5 * Math.PI);
        ctx.lineTo(0, 0);
        ctx.fill();
        ctx.beginPath();
        ctx.arc(0, 0, w, 0, 2 * Math.PI);
        ctx.stroke();
      } else {
        // finished
        ctx.arc(0, 0, w, 0, 2 * Math.PI);
        ctx.stroke();
      }

      ctx.beginPath();
      ctx.globalAlpha *= (0.2 * Math.min(safeP * 2, 100)) / 100;
      ctx.fillStyle = ctx.strokeStyle;
      ctx.arc(0, 0, w, 0, 2 * Math.PI);
      ctx.fill();
    }

    ctx.restore();
  }

  /**
   * Draw a bullet.
   * @param {object} bullet - { x, y, angle, location?, direction?, debugIndex? }
   * @param {object} state - { isSelected?, isHit? }
   */
  bullet(bullet, state = {}) {
    const { ctx, canvasW, canvasH, skin } = this;
    const { x, y, angle: realAngle } = bullet;
    const { isSelected, isHit } = state;

    const { cx, cy } = this.#getPos(x, y);
    const w = canvasW / 80;

    // Rebuild the cached bullet path when the width changed
    if (this.cache.lastCacheW !== canvasW || !this.cache.bulletPath) {
      const path = new Path2D();
      path.arc(0, 0, w, 0.5 * Math.PI, 1.5 * Math.PI);
      path.lineTo(w * 2, 0);
      path.closePath();

      this.cache.bulletPath = path;
      this.cache.lastCacheW = canvasW;
    }

    // (editor) selected object
    if (isSelected) {
      ctx.beginPath();
      ctx.font = this.FONT.debug;
      ctx.fillStyle = "#000";
      ctx.strokeStyle = "#fff";
      ctx.textAlign = bullet.direction === "L" ? "left" : "right";
      ctx.lineWidth = ~~this.CONFIG.UI.DEBUG_TEXT_LINE_WIDTH;

      if (bullet.debugIndex !== undefined) {
        ctx.textBaseline = "bottom";
        this.outlinedText(`Bullet_${bullet.debugIndex}`, cx, cy - 1.5 * w);
      }
      ctx.textBaseline = "top";
      this.outlinedText(
        `(Angle: ${roundLabel(bullet.direction === "L" ? realAngle : realAngle - 180)})`,
        cx,
        cy + 1.5 * w,
      );
      if (bullet.location !== undefined) {
        this.outlinedText(`(Loc: ${bullet.location})`, cx, cy + 1.5 * w + this.CONFIG.UI.DEFAULT_FONT_SIZE);
      }

      ctx.fillStyle = "#ebd534";
    }
    // (editor) object that was hit
    else if (isHit) {
      ctx.fillStyle = "#fb4934";
    } else {
      this.#applyStyle(skin.bullet, 0, 0, w, 100, false);
      if (skin.bullet.outline) this.#applyStyle(skin.bullet.outline, 0, 0, w, 100, true);
    }

    const visualAngleRad = Math.atan2(getSin(realAngle) * canvasH, getCos(realAngle) * canvasW);
    const visualAngle = (visualAngleRad * 180) / Math.PI;

    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate((visualAngle * Math.PI) / 180);

    const path = this.cache.bulletPath;
    ctx.fill(path);
    if (skin.bullet.outline) ctx.stroke(path);

    ctx.restore();
  }

  /**
   * Draw the text defined by a trigger.
   * @param {object} textObj - pattern.trigger[i]
   */
  triggerText(textObj) {
    const { ctx, canvasH } = this;
    const { text, x, y, align, valign, size, weight } = textObj;

    ctx.save();
    ctx.fillStyle = "#fff";

    let fontSize;
    if (size.includes("vh")) fontSize = (canvasH / 100) * Number(size.split("vh")[0]) + "px";
    else fontSize = size;

    ctx.font = `${weight} ${fontSize} Montserrat, Pretendard Variable`;
    ctx.textAlign = align;
    ctx.textBaseline = valign;

    const { cx, cy } = this.#getPos(x, y);
    ctx.fillText(text, cx, cy);

    ctx.restore();
  }

  /**
   * Draw the mouse cursor.
   * @param {object} cursor - { x, y }
   * @param {object} state - { isClicked?, clickedMs? }
   */
  cursor(cursor, state) {
    const { ctx } = this;
    const { x: mouseX, y: mouseY } = cursor;
    const { isClicked = false, clickedMs = -1 } = state;

    const { cx, cy } = this.#getPos(mouseX, mouseY);
    const conf = Config.CURSOR;

    let w = this.CONFIG.CURSOR.SIZE;
    let adder = this.CONFIG.CURSOR.ANIM_SIZE_ADDER;

    // Click animation
    if (clickedMs !== undefined && clickedMs !== -1) {
      const now = Date.now();
      if (isClicked) {
        // grows a little while held
        w = w + adder;
      } else {
        // eases back after release
        if (now < clickedMs + conf.RELEASE_ANIM_LENGTH) {
          const progress = (clickedMs + conf.RELEASE_ANIM_LENGTH - now) / conf.RELEASE_ANIM_LENGTH;
          w = w + adder * progress;
        }
      }
    }

    const sprite = this.#getCursorSprite(Math.round(w));
    ctx.drawImage(sprite.canvas, cx - sprite.half, cy - sprite.half);
  }

  resumePoint(point) {
    const { ctx, canvasW } = this;
    const { cx, cy } = this.#getPos(point.x, point.y);
    const radius = this.CONFIG.CURSOR.SIZE;
    const pulse = (Math.sin(Date.now() / 200) + 1) / 2;

    ctx.save();
    ctx.globalAlpha = 1;
    ctx.lineWidth = canvasW / 400;
    ctx.strokeStyle = "#fff";
    ctx.shadowColor = "rgba(0, 0, 0, 0.5)";
    ctx.shadowBlur = canvasW / 200;
    ctx.beginPath();
    ctx.arc(cx, cy, radius, 0, 2 * Math.PI);
    ctx.stroke();
    ctx.globalAlpha = 0.6 * (1 - pulse);
    ctx.beginPath();
    ctx.arc(cx, cy, radius * (1 + pulse * 0.4), 0, 2 * Math.PI);
    ctx.stroke();
    ctx.restore();
  }

  #getCursorSprite(w) {
    const cached = this.cache.cursor.get(w);
    if (cached) return cached;

    const { canvasW, skin } = this;
    const outline = skin.cursor.outline;
    const blur = canvasW / 100;
    const outlineWidth = outline ? ~~((canvasW / 1000) * outline.width) : 0;
    const half = Math.ceil(w + outlineWidth + blur * 2);
    const { canvas, ctx } = this.#createLayer(half * 2, half * 2);

    ctx.translate(half, half);
    this.#applyStyle(skin.cursor, 0, 0, w, 100, false, ctx);
    if (skin.cursor.type === "gradient") ctx.shadowColor = skin.cursor.stops[0].color;
    else ctx.shadowColor = skin.cursor.color;

    if (outline) {
      this.#applyStyle(outline, 0, 0, w, 100, true, ctx);
      if (outline.type === "gradient") ctx.shadowColor = outline.stops[0].color;
      else ctx.shadowColor = outline.color;
    }

    ctx.beginPath();
    ctx.arc(0, 0, w, 0, 2 * Math.PI);
    ctx.fill();
    ctx.shadowBlur = blur;
    if (outline) ctx.stroke();

    const sprite = { canvas, half };
    this.cache.cursor.set(w, sprite);
    return sprite;
  }

  /**
   * Draw the judgement text.
   * @param {Array<object>} particles - the judgement particles
   */
  judges(particles) {
    const { ctx, canvasH, skin } = this;
    const conf = Config.JUDGE_EFFECT;
    const size = this.CONFIG.JUDGE_EFFECT.SIZE;
    const unit = canvasH / 1000;
    const now = Date.now();

    ctx.save();
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";

    for (let i = particles.length - 1; i >= 0; i--) {
      const p = particles[i];
      const judgeKey = p.judge.toLowerCase();
      const isMiss = judgeKey == "miss";
      const elapsed = now - p.createdAt;
      const exitStart = p.lifeTime * conf.EXIT_FROM;
      const exitDuration = p.lifeTime * conf.EXIT_DURATION;

      const text = p.judge;
      const count = text.length;
      ctx.font = this.FONT.judge;
      const widths = this.#judgeWidths(text);
      const spacing = isMiss
        ? size * conf.MISS_SPACING
        : size * conf.SPACING_FROM * (1 - easeOutCubic(Math.min(1, elapsed / conf.SPACING_DURATION)));
      let x = -(widths.total + spacing * (count - 1)) / 2;
      const lastDelay = (count - 1) * conf.STAGGER;

      const skinPart = p.judgeSkin && skin.judges[judgeKey] ? skin.judges[judgeKey] : JudgeSkin[judgeKey];
      const { cx, cy } = this.#getPos(p.x, p.y);

      ctx.save();
      ctx.translate(cx, cy);
      this.#applyStyle(skinPart, 0, 0, 50, 100, false);
      const fillStyle = ctx.fillStyle;

      for (let c = 0; c < count; c++) {
        const letterX = x + widths.chars[c] / 2;
        x += widths.chars[c] + spacing;
        const local = elapsed - c * conf.STAGGER;
        if (local <= 0) continue;

        let letterY, alpha;
        let whiten = 0;
        if (isMiss) {
          const t = Math.min(1, local / (p.lifeTime - lastDelay));
          letterY = unit * conf.MISS_FALL * easeInQuad(t);
          alpha = 1 - easeInQuad(t);
        } else {
          const exit = easeInQuad(Math.min(1, Math.max(0, local - exitStart) / exitDuration));
          letterY =
            unit * (conf.RISE * (1 - easeOutCubic(Math.min(1, local / conf.ENTER_DURATION))) - conf.EXIT_RISE * exit);
          alpha = Math.min(1, local / conf.FADE_IN) * (1 - exit);
          whiten = conf.WHITE_OPACITY * (1 - Math.min(1, local / conf.WHITE_DURATION));
        }
        if (alpha <= 0) continue;

        ctx.globalAlpha = alpha;
        ctx.fillStyle = fillStyle;
        ctx.fillText(text[c], letterX, letterY);
        if (whiten > 0) {
          ctx.globalAlpha = alpha * whiten;
          ctx.fillStyle = "#FFFFFF";
          ctx.fillText(text[c], letterX, letterY);
        }
      }

      if (p.timing && !isMiss && judgeKey != "perfect") {
        const timingConf = conf.TIMING;
        const exit = easeInQuad(Math.min(1, Math.max(0, elapsed - exitStart) / exitDuration));
        const timingAlpha =
          Math.min(1, Math.max(0, elapsed - lastDelay - timingConf.DELAY) / timingConf.FADE_IN) * (1 - exit);
        if (timingAlpha > 0) {
          const timingSpacing = this.CONFIG.JUDGE_EFFECT.TIMING_SIZE * timingConf.SPACING;
          ctx.globalAlpha = timingAlpha;
          ctx.font = this.FONT.judgeTiming;
          ctx.letterSpacing = `${timingSpacing}px`;
          ctx.fillStyle = TimingColors[p.timing];
          ctx.fillText(p.timing, timingSpacing / 2, size * timingConf.OFFSET);
          ctx.letterSpacing = "0px";
        }
      }

      ctx.restore();
    }

    ctx.restore();
  }

  #judgeWidths(text) {
    let widths = this.cache.judgeWidths.get(text);
    if (!widths) {
      const chars = [];
      let total = 0;
      for (const char of text) {
        const width = this.ctx.measureText(char).width;
        chars.push(width);
        total += width;
      }
      widths = { chars, total };
      this.cache.judgeWidths.set(text, widths);
    }
    return widths;
  }

  /**
   * Draw the click effects.
   * @param {Array<object>} particles
   */
  clickEffects(particles) {
    const { ctx, skin } = this;
    const now = Date.now();

    for (let i = particles.length - 1; i >= 0; i--) {
      const p = particles[i];
      const elapsed = now - p.createdAt;

      if (p.type === "note" && p.judge && p.judge != "Miss") {
        if (p.stage === "tick") this.#holdTickEffect(p, elapsed);
        else if (p.stage === "release") this.#noteHitEffect(p, elapsed, Config.HOLD_EFFECT.RELEASE.BOOST);
        else if (p.noteType == 1) this.#flickHitEffect(p, elapsed);
        else if (p.noteType == 2) this.#holdPressEffect(p, elapsed);
        else this.#noteHitEffect(p, elapsed);
        continue;
      }

      const progress = elapsed / p.lifeTime;
      const easeInProgress = easeInQuad(progress);
      const easeOutProgress = easeOutQuad(progress);

      const { cx, cy } = this.#getPos(p.x, p.y);

      let styleTarget, effectConf;

      if (p.type === "note") {
        effectConf = Config.NOTE_CLICK_EFFECT;
        styleTarget = skin.note[p.noteType] || skin.note[0];
      } else {
        effectConf = Config.CLICK_EFFECT;
        styleTarget = skin.cursor.outline ? skin.cursor.outline : skin.cursor;
      }

      const startW = this.CONFIG.CURSOR.SIZE + this.CONFIG.CURSOR.ANIM_SIZE_ADDER;
      const expandW = this.CONFIG.NOTE_CLICK_EFFECT.SIZE;
      const width = ~~(startW + expandW * easeOutProgress);
      const lineWidth = ~~((1 - easeOutProgress) * this.CONFIG.NOTE_CLICK_EFFECT.LINE_WIDTH);
      const opacity = effectConf.OPACITY - easeInProgress * effectConf.OPACITY;

      if (lineWidth <= 0 || opacity <= 0 || width <= 0) continue;

      ctx.save();
      ctx.beginPath();
      ctx.translate(cx, cy);
      ctx.globalAlpha = opacity / 100;

      this.#applyStyle(styleTarget, 0, 0, width, 100, true);
      ctx.lineWidth = lineWidth;

      ctx.arc(0, 0, width, 0, 2 * Math.PI);
      ctx.stroke();

      ctx.restore();
    }
  }

  #skinColors(skinPart) {
    if (skinPart.type === "gradient") {
      return [skinPart.stops[0].color, skinPart.stops[skinPart.stops.length - 1].color];
    }
    return [skinPart.color, skinPart.color];
  }

  #hitStyle(judge, judgeSkin) {
    const judgeKey = judge.toLowerCase();
    const skinPart = judgeSkin && this.skin.judges[judgeKey] ? this.skin.judges[judgeKey] : JudgeSkin[judgeKey];
    const [colorA, colorB] = this.#skinColors(skinPart);
    const scale = 0.7 + 0.3 * (Config.NOTE_HIT_EFFECT.JUDGE_SCALE[judgeKey] ?? 1);
    return { judgeKey, skinPart, colorA, colorB, scale };
  }

  #noteHitEffect(p, elapsed, boost = 1) {
    const { ctx } = this;
    const conf = Config.NOTE_HIT_EFFECT;
    const style = this.#hitStyle(p.judge, p.judgeSkin);
    const { cx, cy } = this.#getPos(p.x, p.y);

    ctx.save();
    ctx.globalCompositeOperation = "lighter";
    this.#hitScanline(style, cx, cy, elapsed);
    this.#hitGlow(style, cx, cy, elapsed, conf.GLOW.RADIUS * boost);
    ctx.translate(cx, cy);
    this.#hitRing(
      style,
      elapsed,
      conf.RING.LIFETIME,
      conf.RING.START,
      conf.RING.SPREAD * boost,
      conf.RING.LINE_WIDTH,
      1,
    );
    this.#hitDust(p, style, elapsed);
    this.#hitSparks(p, style, elapsed);
    ctx.restore();
  }

  #flickHitEffect(p, elapsed) {
    const { ctx, canvasW } = this;
    const conf = Config.FLICK_HIT_EFFECT;
    const style = this.#hitStyle(p.judge, p.judgeSkin);
    const { colorA, colorB, scale } = style;
    const unit = canvasW / 1000;
    const w = this.CONFIG.NOTE.WIDTH;
    const up = p.direction > 0 ? -1 : 1;
    const { cx, cy } = this.#getPos(p.x, p.y);

    ctx.save();
    ctx.globalCompositeOperation = "lighter";
    this.#hitScanline(style, cx, cy, elapsed);
    this.#hitGlow(style, cx, cy, elapsed, conf.GLOW_RADIUS);

    const beam = conf.BEAM;
    if (elapsed < beam.LIFETIME) {
      const t = elapsed / beam.LIFETIME;
      const head = w * (beam.START + beam.REACH * scale * easeOutExpo(t));
      const tail = w * (beam.TAIL + beam.REACH * scale * easeOutQuad(t));
      if (head - tail >= 1) {
        const gradient = ctx.createLinearGradient(cx, cy + up * tail, cx, cy + up * head);
        gradient.addColorStop(0, hexadecimal(colorB, 0));
        gradient.addColorStop(1, hexadecimal(colorA, 90));
        ctx.globalAlpha = 1 - easeInQuad(t);
        ctx.strokeStyle = gradient;
        ctx.lineCap = "round";
        ctx.lineWidth = beam.LINE_WIDTH * unit * (1 - beam.TAPER * t);
        ctx.beginPath();
        ctx.moveTo(cx, cy + up * tail);
        ctx.lineTo(cx, cy + up * head);
        ctx.stroke();
      }
    }

    ctx.translate(cx, cy);

    const chevron = conf.CHEVRON;
    const count = chevron.COUNT[style.judgeKey] ?? 1;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    for (let i = 0; i < count; i++) {
      const t = (elapsed - i * chevron.STAGGER) / chevron.LIFETIME;
      if (t <= 0 || t >= 1) continue;
      const e = easeOutCubic(t);
      const distance = w * (chevron.DISTANCE + (chevron.TRAVEL + i * chevron.TRAVEL_STEP) * scale * e);
      const half = w * (chevron.WIDTH + chevron.WIDTH_GROW * e) * (1 - i * chevron.WIDTH_STEP);
      ctx.save();
      ctx.scale(1, p.direction);
      ctx.translate(0, -distance);
      ctx.globalAlpha = (1 - easeInQuad(t)) * (i === 0 ? 1 : 0.8 - i * 0.1);
      if (i === 0) ctx.strokeStyle = "#FFFFFF";
      else this.#applyStyle(style.skinPart, 0, 0, w, 100, true);
      ctx.lineWidth = chevron.LINE_WIDTH * unit * (1 - chevron.TAPER * t);
      ctx.beginPath();
      ctx.moveTo(-half, half * chevron.DEPTH);
      ctx.lineTo(0, 0);
      ctx.lineTo(half, half * chevron.DEPTH);
      ctx.stroke();
      ctx.restore();
    }

    this.#hitDust(p, style, elapsed);
    ctx.restore();
  }

  #holdPressEffect(p, elapsed) {
    const { ctx, canvasW } = this;
    const conf = Config.HOLD_EFFECT.PRESS;
    const style = this.#hitStyle(p.judge, p.judgeSkin);
    const unit = canvasW / 1000;
    const w = this.CONFIG.NOTE.WIDTH;
    const { cx, cy } = this.#getPos(p.x, p.y);

    ctx.save();
    ctx.globalCompositeOperation = "lighter";
    this.#hitGlow(style, cx, cy, elapsed, conf.GLOW_RADIUS);
    if (elapsed < conf.RING_LIFETIME) {
      const t = elapsed / conf.RING_LIFETIME;
      ctx.translate(cx, cy);
      ctx.globalAlpha = Math.min(1, t * 4) * (1 - easeInQuad(t));
      this.#applyStyle(style.skinPart, 0, 0, Math.round(w * 3), 100, true);
      ctx.lineWidth = (1.5 + 3 * t) * unit;
      ctx.beginPath();
      ctx.arc(0, 0, w * (conf.RING_FROM - (conf.RING_FROM - conf.RING_TO) * easeOutCubic(t)), 0, 2 * Math.PI);
      ctx.stroke();
    }
    ctx.restore();
  }

  #holdTickEffect(p, elapsed) {
    const { ctx } = this;
    const conf = Config.HOLD_EFFECT.TICK;
    const style = this.#hitStyle(p.judge, p.judgeSkin);
    const { cx, cy } = this.#getPos(p.x, p.y);

    ctx.save();
    ctx.globalCompositeOperation = "lighter";
    ctx.translate(cx, cy);
    this.#hitRing(style, elapsed, conf.LIFETIME, conf.START, conf.SPREAD, conf.LINE_WIDTH, conf.OPACITY);
    ctx.restore();
  }

  #hitScanline(style, cx, cy, elapsed) {
    const scan = Config.NOTE_HIT_EFFECT.SCANLINE;
    if (style.judgeKey != "perfect" || elapsed >= scan.LIFETIME) return;
    const { ctx, canvasW } = this;
    const t = elapsed / scan.LIFETIME;
    const height = (scan.HEIGHT * (canvasW / 1000) + 0.6) * (1 - 0.5 * t);
    const half = canvasW * scan.REACH * (0.6 + 0.4 * easeOutCubic(t));
    const x0 = Math.max(0, cx - half);
    const x1 = Math.min(canvasW, cx + half);
    if (x1 - x0 <= 1) return;
    const gradient = ctx.createLinearGradient(x0, 0, x1, 0);
    gradient.addColorStop(0, hexadecimal(style.colorB, 0));
    gradient.addColorStop(Math.max(0, Math.min(1, (cx - x0) / (x1 - x0))), "#FFFFFF");
    gradient.addColorStop(1, hexadecimal(style.colorA, 0));
    ctx.globalAlpha = scan.OPACITY * (1 - easeInQuad(t));
    ctx.fillStyle = gradient;
    ctx.fillRect(x0, cy - height / 2, x1 - x0, height);
  }

  #hitGlow(style, cx, cy, elapsed, radiusScale) {
    const glow = Config.NOTE_HIT_EFFECT.GLOW;
    if (elapsed >= glow.LIFETIME) return;
    const { ctx } = this;
    const t = elapsed / glow.LIFETIME;
    const radius = this.CONFIG.NOTE.WIDTH * radiusScale * style.scale * (0.85 + 0.15 * easeOutQuad(t));
    const gradient = ctx.createRadialGradient(cx, cy, 0, cx, cy, radius);
    gradient.addColorStop(0, "#FFFFFF");
    gradient.addColorStop(0.45, hexadecimal(style.colorA, 50));
    gradient.addColorStop(1, hexadecimal(style.colorB, 0));
    ctx.globalAlpha = glow.OPACITY * Math.pow(1 - t, 1.5);
    ctx.fillStyle = gradient;
    ctx.beginPath();
    ctx.arc(cx, cy, radius, 0, 2 * Math.PI);
    ctx.fill();
  }

  #hitRing(style, elapsed, lifeTime, start, spread, lineWidthScale, opacity) {
    if (elapsed >= lifeTime) return;
    const { ctx, canvasW } = this;
    const ring = Config.NOTE_HIT_EFFECT.RING;
    const w = this.CONFIG.NOTE.WIDTH;
    const t = elapsed / lifeTime;
    const swell = t < ring.SWELL ? easeOutQuad(t / ring.SWELL) : 1 - easeInQuad((t - ring.SWELL) / (1 - ring.SWELL));
    const lineWidth = lineWidthScale * (canvasW / 1000) * swell;
    if (lineWidth <= 0.3) return;
    const radius = w * (start + spread * style.scale * easeOutCubic(t));
    ctx.globalAlpha = opacity * (1 - Math.pow(t, ring.FADE_POWER));
    this.#applyStyle(style.skinPart, 0, 0, Math.round(w * 3), 100, true);
    ctx.lineWidth = lineWidth;
    ctx.beginPath();
    ctx.arc(0, 0, radius, 0, 2 * Math.PI);
    ctx.stroke();
  }

  #hitDust(p, style, elapsed) {
    const { ctx } = this;
    const dustConf = Config.NOTE_HIT_EFFECT.DUST;
    const w = this.CONFIG.NOTE.WIDTH;
    const dustColors = [style.colorA, style.colorB, "#FFFFFF"];
    for (let d = 0; d < p.dust.length; d++) {
      const dust = p.dust[d];
      const age = elapsed - dust.delay;
      if (age <= 0 || age >= dust.lifeTime) continue;
      const t = age / dust.lifeTime;
      const sec = age / 1000;
      const grow = t < dustConf.GROW ? easeOutQuad(t / dustConf.GROW) : 1 - dustConf.SHRINK * t;
      const radius = w * dust.size * grow;
      if (radius <= 0.3) continue;
      const distance = (w * dust.speed * style.scale * (1 - Math.exp(-dustConf.DRAG * sec))) / dustConf.DRAG;
      const twinkle = 0.6 + 0.4 * Math.sin(sec * dustConf.TWINKLE + dust.phase);
      ctx.globalAlpha = (1 - t) * twinkle;
      ctx.fillStyle = dustColors[dust.color];
      ctx.beginPath();
      ctx.arc(
        Math.cos(dust.angle) * distance,
        Math.sin(dust.angle) * distance - w * p.dustRise * sec,
        radius,
        0,
        2 * Math.PI,
      );
      ctx.fill();
    }
  }

  #hitSparks(p, style, elapsed) {
    if (!p.sparks || !p.sparks.length) return;
    const { ctx, canvasW } = this;
    const conf = Config.HOLD_EFFECT.RELEASE.SPARK;
    const w = this.CONFIG.NOTE.WIDTH;
    ctx.lineCap = "round";
    for (const spark of p.sparks) {
      const age = elapsed - spark.delay;
      if (age <= 0 || age >= spark.lifeTime) continue;
      const t = age / spark.lifeTime;
      const sec = age / 1000;
      const head = w * (0.8 + (spark.speed * style.scale * (1 - Math.exp(-conf.DRAG * sec))) / conf.DRAG);
      const tail = Math.max(w * 0.8, head - w * spark.length * (1 - t));
      const ux = Math.cos(spark.angle);
      const uy = Math.sin(spark.angle);
      const gradient = ctx.createLinearGradient(ux * tail, uy * tail, ux * head, uy * head);
      gradient.addColorStop(0, hexadecimal(style.colorB, 0));
      gradient.addColorStop(1, "#FFFFFF");
      ctx.globalAlpha = 1 - easeInQuad(t);
      ctx.strokeStyle = gradient;
      ctx.lineWidth = (1.8 * (canvasW / 1000) + 0.4) * (1 - t);
      ctx.beginPath();
      ctx.moveTo(ux * tail, uy * tail);
      ctx.lineTo(ux * head, uy * head);
      ctx.stroke();
    }
  }

  /**
   * Draw the effect around a hold note while it is being held.
   * @param {object} hold - { x, y, judge, judgeSkin, heldBeats, lastTickAt, motes }
   */
  holdEffect(hold) {
    const { ctx, canvasW } = this;
    const conf = Config.HOLD_EFFECT;
    const orbit = conf.ORBIT;
    const now = Date.now();
    const style = this.#hitStyle(hold.judge, hold.judgeSkin);
    const { colorA, colorB } = style;
    const unit = canvasW / 1000;
    const w = this.CONFIG.NOTE.WIDTH;
    const { cx, cy } = this.#getPos(hold.x, hold.y);

    ctx.save();
    ctx.globalCompositeOperation = "lighter";

    const mote = conf.MOTE;
    for (const m of hold.motes) {
      const t = (now - m.createdAt) / mote.LIFETIME;
      if (t <= 0 || t >= 1) continue;
      const radius = w * (mote.FROM - mote.TRAVEL * easeInQuad(t));
      ctx.globalAlpha = Math.sin(Math.PI * t) * 0.9;
      ctx.fillStyle = t > 0.5 ? "#FFFFFF" : colorA;
      ctx.beginPath();
      ctx.arc(cx + Math.cos(m.angle) * radius, cy + Math.sin(m.angle) * radius, w * mote.SIZE, 0, 2 * Math.PI);
      ctx.fill();
    }

    const flash = hold.lastTickAt ? Math.exp(-(now - hold.lastTickAt) / orbit.FLASH_DURATION) : 0;
    const radius = w * orbit.RADIUS;
    const halfWidth = (orbit.LINE_WIDTH * unit + 0.4) / 2;
    const trail = ((orbit.TRAIL[style.judgeKey] ?? orbit.TRAIL.great) * Math.PI) / 180;
    const angle = -Math.PI / 2 + (hold.heldBeats / orbit.BEATS_PER_TURN) * 2 * Math.PI;
    const steps = 48;
    for (let h = 0; h < orbit.COUNT; h++) {
      const head = angle + (h * 2 * Math.PI) / orbit.COUNT;
      const start = head - trail;
      const f = trail / (2 * Math.PI);
      let fill = colorA;
      if (ctx.createConicGradient) {
        fill = ctx.createConicGradient(start, cx, cy);
        fill.addColorStop(0, hexadecimal(colorB, 0));
        fill.addColorStop(f * 0.55, hexadecimal(colorB, 35));
        fill.addColorStop(f * 0.85, hexadecimal(colorA, 85));
        fill.addColorStop(f, "#FFFFFF");
        fill.addColorStop(Math.min(1, f + 0.001), hexadecimal(colorB, 0));
      }
      ctx.beginPath();
      for (let k = 0; k <= steps; k++) {
        const u = k / steps;
        const a = start + u * trail;
        const r = radius + halfWidth * Math.sqrt(u);
        if (k) ctx.lineTo(cx + Math.cos(a) * r, cy + Math.sin(a) * r);
        else ctx.moveTo(cx + Math.cos(a) * r, cy + Math.sin(a) * r);
      }
      for (let k = steps; k >= 0; k--) {
        const u = k / steps;
        const a = start + u * trail;
        const r = radius - halfWidth * Math.sqrt(u);
        ctx.lineTo(cx + Math.cos(a) * r, cy + Math.sin(a) * r);
      }
      ctx.closePath();
      ctx.globalAlpha = 0.6 + 0.4 * flash;
      ctx.fillStyle = fill;
      ctx.fill();

      ctx.globalAlpha = 1;
      ctx.fillStyle = "#FFFFFF";
      ctx.beginPath();
      ctx.arc(
        cx + Math.cos(head) * radius,
        cy + Math.sin(head) * radius,
        w * (orbit.HEAD + orbit.HEAD_FLASH * flash),
        0,
        2 * Math.PI,
      );
      ctx.fill();
    }

    ctx.restore();
  }

  /**
   * Draw the explosion particles.
   * @param {Array<object>} particles
   */
  explosions(particles) {
    const { ctx } = this;
    const now = Date.now();
    const skin = this.skin.bullet;
    const isGradient = skin.type === "gradient";

    ctx.save();
    if (!isGradient) this.#applyStyle(skin, 0, 0, 0, 100, false);

    for (let i = particles.length - 1; i >= 0; i--) {
      const p = particles[i];
      const elapsed = now - p.createdAt;

      const progress = Math.min(1, elapsed / p.lifeTime);
      const easeVal = easeOutQuart(progress);

      const currentX = p.startX + p.dx * easeVal;
      const currentY = p.startY + p.dy * easeVal;
      if (isOffscreen(currentX, currentY)) continue;

      const { cx, cy } = this.#getPos(currentX, currentY);
      const size = ~~(this.CONFIG.EXPLODE_EFFECT.SIZE * (1 - easeVal));

      if (size <= 0) continue;

      if (isGradient) {
        ctx.save();
        ctx.translate(cx, cy);
        this.#applyStyle(skin, 0, 0, size, 100, false);
        ctx.beginPath();
        ctx.arc(0, 0, size, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
      } else {
        ctx.beginPath();
        ctx.arc(cx, cy, size, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    ctx.restore();
  }

  #createLayer(w, h) {
    const canvas = document.createElement("canvas");
    canvas.width = Math.max(1, Math.ceil(w));
    canvas.height = Math.max(1, Math.ceil(h));
    return { canvas, ctx: canvas.getContext("2d") };
  }

  #outlinedTextLayer(text, size, lineWidth, strokeStyle, withFill) {
    const font = `800 ${size}px Montserrat`;
    this.ctx.save();
    this.ctx.font = font;
    const textW = this.ctx.measureText(text).width;
    this.ctx.restore();

    const pad = lineWidth + size * 0.2;
    const { canvas, ctx } = this.#createLayer(textW + pad * 2, size + pad * 2);
    const cx = canvas.width / 2;
    const cy = canvas.height / 2;

    ctx.font = font;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.lineJoin = "round";
    ctx.lineWidth = lineWidth;
    ctx.strokeStyle = strokeStyle(ctx, cx, cy);
    ctx.strokeText(text, cx, cy);
    ctx.globalCompositeOperation = "destination-out";
    ctx.fillStyle = "#FFF";
    ctx.fillText(text, cx, cy);
    ctx.globalCompositeOperation = "source-over";
    if (withFill) ctx.fillText(text, cx, cy);

    return { canvas, size };
  }

  #getFinalEffectCache(effectNum) {
    const cached = this.cache.finalEffect.get(effectNum);
    if (cached) return cached;

    const text = effectNum == 0 ? "ALL PERFECT" : "FULL COMBO";
    const { BACKGROUND, MAIN, OUTLINE } = this.CONFIG.FINAL_EFFECT;

    const backgroundSize = BACKGROUND.FONT_SIZE;
    const backgroundFont = `800 ${backgroundSize}px Montserrat`;
    this.ctx.save();
    this.ctx.font = backgroundFont;
    const backgroundTextW = this.ctx.measureText(text).width;
    this.ctx.restore();

    const backgroundPad = ~~(backgroundSize * 0.2);
    const background = this.#createLayer(backgroundTextW + backgroundPad * 2, backgroundSize + backgroundPad * 2);
    const bgCtx = background.ctx;
    const grd = bgCtx.createLinearGradient(0, backgroundPad, 0, backgroundPad + backgroundSize);
    grd.addColorStop(0, "rgba(255, 255, 255, 0.2)");
    grd.addColorStop(1, "rgba(255, 255, 255, 0)");
    bgCtx.font = backgroundFont;
    bgCtx.fillStyle = grd;
    bgCtx.textAlign = "left";
    bgCtx.textBaseline = "top";
    bgCtx.fillText(text, backgroundPad, backgroundPad);

    const outlineToMainRatio = OUTLINE.FONT_SIZE_END / MAIN.FONT_SIZE_END;
    const strokeStyle = (gradientSpan) => (ctx, cx, cy) => {
      if (effectNum != 0) return "#F0C21D";
      const g = ctx.createLinearGradient(cx, cy - gradientSpan / 2, cx, cy + gradientSpan / 2);
      g.addColorStop(0, "#f581ff");
      g.addColorStop(0.5, "#77B6F4");
      g.addColorStop(1, "#43DDA6");
      return g;
    };

    const outlineSize = OUTLINE.FONT_SIZE_START;
    const mainSize = MAIN.FONT_SIZE_START;
    const outline = this.#outlinedTextLayer(
      text,
      outlineSize,
      (OUTLINE.LINE_WIDTH * outlineSize) / OUTLINE.FONT_SIZE_END,
      strokeStyle(outlineSize),
      false,
    );
    const main = this.#outlinedTextLayer(
      text,
      mainSize,
      (MAIN.LINE_WIDTH * mainSize) / MAIN.FONT_SIZE_END,
      strokeStyle(mainSize * outlineToMainRatio),
      true,
    );

    const entry = { background: background.canvas, backgroundPad, backgroundSize, outline, main };
    this.cache.finalEffect.set(effectNum, entry);
    return entry;
  }

  #getComboAlertCache(count) {
    const cached = this.cache.comboAlert;
    if (cached && cached.count === count) return cached;

    const size = ~~(this.canvasH / 5);
    const font = `700 ${size}px Montserrat, Pretendard Variable, Pretendard`;
    this.ctx.save();
    this.ctx.font = font;
    const textW = this.ctx.measureText(count).width;
    this.ctx.restore();

    const pad = size * 0.2;
    const { canvas, ctx } = this.#createLayer(textW + pad * 2, size + pad * 2);
    ctx.font = font;
    ctx.fillStyle = "rgb(200, 200, 200)";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(count, canvas.width / 2, canvas.height / 2);

    this.cache.comboAlert = { count, canvas };
    return this.cache.comboAlert;
  }

  /**
   * Draw the combo alert.
   * @param {number} count - the combo to show
   * @param {number} startMs - when the alert started
   */
  comboAlert(count, startMs) {
    const elapsed = Date.now() - startMs;
    if (elapsed < 0 || elapsed >= 1000) return;

    let opacity;
    if (elapsed < 400) opacity = elapsed / 1200;
    else if (elapsed < 600) opacity = 0.33;
    else opacity = (1000 - elapsed) / 1200;

    const scale = easeOutSine(elapsed / 1000);
    if (opacity <= 0 || scale <= 0) return;

    const { ctx, canvasW, canvasH } = this;
    const { canvas } = this.#getComboAlertCache(count);
    const w = canvas.width * scale;
    const h = canvas.height * scale;

    ctx.save();
    ctx.globalAlpha = opacity;
    ctx.drawImage(canvas, (canvasW - w) / 2, (canvasH - h) / 2, w, h);
    ctx.restore();
  }

  /**
   * Draw the FC / AP effect.
   * @param {number} effectNum - 0: AP / 1 : FC
   * @param {number} effectMs - when the effect started
   */
  finalEffect(effectNum, effectMs) {
    const { ctx, canvasW, canvasH } = this;
    const now = Date.now();

    const duration = Config.FINAL_EFFECT.LIFETIME;
    const p = easeOutQuart(Math.min(1, (now - effectMs) / duration));

    const baseAlpha = Math.max(
      0,
      Math.min((now - effectMs) / 200, Math.min(1, (effectMs + duration - 500 - now) / 500)),
    );
    if (baseAlpha <= 0) return;

    const { BACKGROUND, MAIN, OUTLINE } = this.CONFIG.FINAL_EFFECT;
    const { background, backgroundPad, backgroundSize, outline, main } = this.#getFinalEffectCache(effectNum);

    ctx.save();
    ctx.globalAlpha = baseAlpha;

    const backgroundX = ~~(BACKGROUND.START_X + (BACKGROUND.FINAL_X - BACKGROUND.START_X) * p);
    ctx.drawImage(background, -backgroundX - backgroundPad, -BACKGROUND.Y - backgroundPad);
    ctx.drawImage(
      background,
      canvasW + backgroundX - background.width + backgroundPad,
      canvasH + BACKGROUND.Y - backgroundSize - backgroundPad,
    );

    const outlineTextSize = OUTLINE.FONT_SIZE_START + (OUTLINE.FONT_SIZE_END - OUTLINE.FONT_SIZE_START) * p;
    const mainTextSize = MAIN.FONT_SIZE_START + (MAIN.FONT_SIZE_END - MAIN.FONT_SIZE_START) * p;

    const drawScaled = (layer, textSize, alpha) => {
      const scale = textSize / layer.size;
      const w = layer.canvas.width * scale;
      const h = layer.canvas.height * scale;
      ctx.globalAlpha = alpha;
      ctx.drawImage(layer.canvas, (canvasW - w) / 2, (canvasH - h) / 2, w, h);
    };
    drawScaled(outline, outlineTextSize, baseAlpha / 3);
    drawScaled(main, mainTextSize, baseAlpha);

    ctx.restore();
  }

  /**
   * Draw the key input log overlay.
   * @param {Array} keyInput - the key input entries
   * @param {number} keyInputTime - when the last key input happened
   */
  keyInputUI(keyInput, keyInputTime) {
    if (keyInput.length === 0) return;

    // Nothing is drawn 4 seconds after the last input
    if (keyInput[keyInput.length - 1].time + 4000 <= Date.now()) return;

    const { ctx, canvasW, canvasH } = this;
    const now = Date.now();

    // Fade out starts 3 seconds after the last input
    let alpha = 1;
    if (keyInput[keyInput.length - 1].time + 3000 <= now) {
      alpha = 1 - (now - keyInput[keyInput.length - 1].time - 3000) / 1000;
      if (alpha <= 0) return;
    }

    // A new input pushes the row aside
    let animDuration = 0;
    let animX = 0;
    if (keyInputTime + 100 >= now) {
      animDuration = 1 - easeOutQuart((now - keyInputTime) / 100);
      animX = animDuration * (canvasW / 100 + canvasW / 200);
    }

    for (let i = keyInput.length - 1; i >= 0; i--) {
      let j = i - keyInput.length + 13;
      let partAlpha = alpha;

      // Fade-in of the entering box
      if (j < 8) {
        partAlpha *= (1 / 8) * (j + animDuration);
      }

      ctx.save();
      ctx.globalAlpha = partAlpha;

      const judge = keyInput[i].judge;
      let color = KeyInputColors[judge];

      const boxX = canvasW * 0.08 - canvasH / 15 + (keyInput.length - i - 1) * (canvasW / 100 + canvasW / 200) - animX;
      const boxY = canvasH * 0.05;
      const boxSize = canvasW / 100;

      ctx.beginPath();
      ctx.fillStyle = color;
      ctx.strokeStyle = "#fff";
      ctx.lineWidth = canvasW / 800;

      ctx.roundRect(boxX, boxY, boxSize, boxSize, [canvasW / 700]);
      ctx.fill();
      ctx.stroke();

      ctx.beginPath();
      ctx.fillStyle = "#fff";
      ctx.font = this.FONT.keyInput;
      ctx.textBaseline = "top";
      ctx.textAlign = "center";

      const textX = boxX + canvasW / 200;
      const textY = boxY + boxSize + canvasH / 200;

      ctx.fillText(keyInput[i].key[0], textX, textY);

      ctx.restore();
    }
  }

  /**
   * Get the beat pulse.
   * @param {number} [beats] - current beat
   * @returns {number} 1 on the beat, fading to 0
   */
  #beatPulse(beats) {
    return beats === undefined ? 0 : (1 - (beats - Math.floor(beats))) ** 2;
  }

  /**
   * Draw the progress line along the bottom edge.
   * @param {number} percentage - progress, 0 to 1
   * @param {number} [beats] - current beat, pulses the playhead
   */
  progressBarUI(percentage, beats) {
    const { ctx, canvasW, canvasH } = this;
    const unit = canvasH / 1080;
    const height = Math.max(2, Math.round(4 * unit));
    const headX = canvasW * Math.min(1, Math.max(0, percentage));
    const pulse = this.#beatPulse(beats);

    ctx.save();
    ctx.fillStyle = "#fff";

    // Track
    ctx.globalAlpha = 0.16;
    ctx.fillRect(0, canvasH - height, canvasW, height);

    // Fill
    const fill = ctx.createLinearGradient(0, 0, Math.max(1, headX), 0);
    fill.addColorStop(0, "rgba(255, 255, 255, 0.35)");
    fill.addColorStop(1, "#fff");
    ctx.globalAlpha = 1;
    ctx.fillStyle = fill;
    ctx.fillRect(0, canvasH - height, headX, height);

    // Playhead
    const radius = 54 * unit;
    const glow = ctx.createRadialGradient(headX, canvasH, 0, headX, canvasH, radius);
    glow.addColorStop(0, "#fff");
    glow.addColorStop(0.35, "rgba(255, 255, 255, 0.28)");
    glow.addColorStop(1, "rgba(255, 255, 255, 0)");
    ctx.globalAlpha = 0.22 + 0.4 * pulse;
    ctx.fillStyle = glow;
    ctx.fillRect(headX - radius, canvasH - radius, radius * 2, radius);
    const headWidth = Math.max(2, 3 * unit);
    const headHeight = (9 + 5 * pulse) * unit;
    ctx.globalAlpha = 1;
    ctx.fillStyle = "#fff";
    ctx.fillRect(headX - headWidth / 2, canvasH - headHeight, headWidth, headHeight);
    ctx.restore();
  }

  /**
   * Draw the score panel and the album art.
   * @param {object} data - { score, combo, difficulty }
   * @param {HTMLImageElement} albumImg
   */
  scorePanelUI(data, albumImg) {
    const { ctx } = this;
    const { score, combo, difficulty } = data;
    const now = Date.now();

    // 1. Score animation
    const s = this.animState.score;

    // A changed score becomes the new target
    if (score !== s.target) {
      s.start = s.current;
      s.target = score;
      s.startTime = now;
    }

    // Counts up over 0.5s
    const scoreElapsed = now - s.startTime;
    if (scoreElapsed < 500) {
      const progress = easeOutQuart(scoreElapsed / 500);
      s.current = s.start + (s.target - s.start) * progress;
    } else {
      s.current = s.target;
    }

    // 2. Combo animation
    const c = this.animState.combo;

    // A higher combo restarts the pop
    if (combo > c.value) {
      c.startTime = now;
    }
    c.value = combo;

    // Pops for 0.5s, then shrinks back
    const comboElapsed = now - c.startTime;
    let comboScale = 0;
    if (comboElapsed < 500) {
      comboScale = Math.max(0, 1 - easeOutQuart(comboElapsed / 500));
    }

    // 3. Rendering
    ctx.save();

    ctx.beginPath();

    ctx.fillStyle = DiffColors[difficulty] ?? "#6021ff"; // EZ / MID / HARD / TEST

    const Conf = this.CONFIG.UI.SCORE_PANEL;
    const xBase = Conf.X_BASE;
    const yBase = Conf.Y_BASE;
    const size = Conf.SIZE;
    const padding = Conf.PADDING;
    const margin = Conf.MARGIN;
    const border = Conf.BORDER;
    const fontSize = Conf.FONT_SIZE;

    ctx.rect(xBase, yBase, size + padding, size + padding);
    ctx.fill();

    ctx.beginPath();
    ctx.fillStyle = "#fff";
    ctx.rect(xBase - border, yBase - border, size + padding, size + padding);
    ctx.fill();

    if (albumImg) {
      ctx.drawImage(albumImg, xBase, yBase, size, size);
    }

    ctx.beginPath();
    ctx.font = this.FONT.scorePanel;
    ctx.textAlign = "right";
    ctx.textBaseline = "top";

    ctx.fillText(numberWithCommas(s.current), xBase - margin, yBase);

    const comboSize = 1 + comboScale;
    ctx.font = this.FONT.combo[Math.round(comboScale * 2)];
    ctx.translate(xBase - margin, yBase + fontSize);
    ctx.scale(comboSize, comboSize);
    ctx.fillText(`${combo}x`, 0, 0);

    ctx.restore();
  }

  /**
   * Get how recently a displayed value changed.
   * @param {"speed" | "bpm"} key
   * @param {number} value
   * @param {boolean} animate - false takes the value without a highlight
   * @returns {{ highlight: number, direction: number }} highlight is 1 right after a change, fading to 0
   */
  #systemInfoChange(key, value, animate) {
    const state = this.animState.systemInfo[key];
    const now = Date.now();
    if (state.value !== null && state.value !== value) {
      state.direction = Math.sign(value - state.value);
      state.startTime = now;
    }
    if (!animate) state.startTime = 0;
    state.value = value;
    return { highlight: Math.max(0, 1 - (now - state.startTime) / 800), direction: state.direction };
  }

  #speedText(speed) {
    return Number.isInteger(speed) ? speed.toFixed(1) : String(speed);
  }

  /**
   * Draw the arrow shown while a value changes.
   * @param {number} x - centre
   * @param {number} y - centre
   * @param {number} size - half width
   * @param {{ highlight: number, direction: number }} change
   */
  #changeArrow(x, y, size, { highlight, direction }) {
    if (highlight <= 0) return;
    const { ctx } = this;
    const h = size * 0.7 * direction;
    ctx.save();
    ctx.globalAlpha = highlight;
    ctx.fillStyle = direction > 0 ? ChangeColors.up : ChangeColors.down;
    ctx.beginPath();
    ctx.moveTo(x - size, y + h);
    ctx.lineTo(x + size, y + h);
    ctx.lineTo(x, y - h);
    ctx.fill();
    ctx.restore();
  }

  /**
   * Draw a value under its label.
   * @param {object} stat - { x, label, value, change?, alignRight? } (x is the right edge with alignRight)
   */
  #stat({ x, label, value, change, alignRight = false }) {
    const { ctx, canvasH } = this;
    const { VALUE_SIZE, LABEL_SIZE, MARGIN } = this.CONFIG.SYSTEM_INFO;
    const valueY = canvasH - MARGIN;
    const labelY = valueY - VALUE_SIZE * 0.95;

    ctx.textAlign = alignRight ? "right" : "left";
    ctx.font = this.FONT.statLabel;
    ctx.globalAlpha = 0.6;
    ctx.fillText(label, x, labelY);
    if (change) {
      const arrowX = x + ctx.measureText(label).width + LABEL_SIZE * 0.85;
      this.#changeArrow(arrowX, labelY - LABEL_SIZE * 0.32, LABEL_SIZE * 0.36, change);
    }

    ctx.font = this.FONT.statValue;
    ctx.globalAlpha = 0.85 + 0.15 * (change?.highlight ?? 0);
    ctx.fillText(value, x, valueY);
  }

  /**
   * Draw a unit with its bold value and change arrow outside of it.
   * @param {object} item - { x, y, value, unit, change, side } (x is the inner edge, side is -1: left, 1: right)
   */
  #systemInfoItem({ x, y, value, unit, change, side }) {
    const { ctx } = this;
    const size = this.CONFIG.SYSTEM_INFO.SIZE;
    const textY = y + size * 0.04;
    const gap = size * 0.32;
    const { highlight } = change;

    ctx.textAlign = side < 0 ? "right" : "left";
    ctx.font = this.FONT.systemInfoUnit;
    ctx.globalAlpha = 0.5 + 0.3 * highlight;
    ctx.fillText(unit, x, textY);
    const valueX = x + side * (ctx.measureText(unit).width + gap);

    ctx.font = this.FONT.systemInfoValue;
    ctx.globalAlpha = 0.75 + 0.25 * highlight;
    ctx.fillText(value, valueX, textY);

    const arrowSize = size * 0.24;
    this.#changeArrow(valueX + side * (ctx.measureText(value).width + gap + arrowSize), y, arrowSize, change);
  }

  /**
   * Editor: speed and BPM on both sides of the canvas centre.
   * @param {object} info - { speed, bpm, offset, y, animate } (offset is the distance from the centre)
   */
  songInfoUI({ speed, bpm, offset, y, animate }) {
    const { ctx, canvasW } = this;

    ctx.save();
    ctx.fillStyle = "#fff";
    ctx.textBaseline = "middle";
    this.#systemInfoItem({
      x: canvasW / 2 - offset,
      y,
      value: this.#speedText(speed),
      unit: "speed",
      change: this.#systemInfoChange("speed", speed, animate),
      side: -1,
    });
    this.#systemInfoItem({
      x: canvasW / 2 + offset,
      y,
      value: String(bpm),
      unit: "bpm",
      change: this.#systemInfoChange("bpm", bpm, animate),
      side: 1,
    });
    ctx.restore();
  }

  /**
   * Draw the system info.
   * @param {object} info - { speed, bpm, beats?, fps?, auto? }
   */
  systemInfoUI(info) {
    const { ctx, canvasW, canvasH } = this;
    const { speed, bpm, beats, fps, auto } = info;
    const { VALUE_SIZE, MARGIN } = this.CONFIG.SYSTEM_INFO;

    ctx.save();
    ctx.fillStyle = "#fff";
    ctx.textBaseline = "alphabetic";

    // Speed & BPM (bottom left)
    if (speed !== undefined && bpm !== undefined) {
      const barWidth = Math.max(2, Math.round(canvasH / 400));
      const barHeight = VALUE_SIZE * 1.5;
      ctx.globalAlpha = 0.35 + 0.6 * this.#beatPulse(beats);
      ctx.fillRect(MARGIN, canvasH - MARGIN - barHeight, barWidth, barHeight);

      const speedX = MARGIN + barWidth + VALUE_SIZE * 0.45;
      this.#stat({
        x: speedX,
        label: "speed",
        value: this.#speedText(speed),
        change: this.#systemInfoChange("speed", speed, true),
      });
      this.#stat({
        x: speedX + VALUE_SIZE * 3.4,
        label: "bpm",
        value: String(bpm),
        change: this.#systemInfoChange("bpm", bpm, true),
      });
    }

    // FPS (bottom right)
    if (fps !== undefined) this.#stat({ x: canvasW - MARGIN, label: "fps", value: String(fps), alignRight: true });

    // Auto play (top center)
    if (auto) {
      ctx.globalAlpha = 0.5;
      ctx.font = this.FONT.systemInfo;
      ctx.textBaseline = "middle";
      ctx.textAlign = "center";
      ctx.fillText("AUTO PLAY", canvasW / 2, canvasH * 0.05 + canvasW / 200);
    }

    ctx.restore();
  }

  /** Editor: overlay prompting for a trigger. */
  triggerAddOverlay() {
    const { ctx, canvasW, canvasH } = this;

    ctx.save();
    ctx.fillStyle = "rgba(0, 0, 0, 0.5)";
    ctx.fillRect(0, 0, canvasW, canvasH);

    ctx.beginPath();
    ctx.fillStyle = "#FFF";
    ctx.strokeStyle = "#FFF";
    ctx.lineWidth = 2;

    const w = canvasW / 40;

    ctx.moveTo(canvasW / 2, canvasH / 2 - w);
    ctx.lineTo(canvasW / 2, canvasH / 2);
    ctx.moveTo(canvasW / 2 - w / 2, canvasH / 2 - w / 2);
    ctx.lineTo(canvasW / 2 + w / 2, canvasH / 2 - w / 2);
    ctx.stroke();

    ctx.font = this.FONT.debug;
    ctx.textAlign = "center";
    ctx.textBaseline = "top";
    ctx.fillText("Add trigger", canvasW / 2, canvasH / 2 + 10);
    ctx.restore();
  }

  /** Editor: centre crosshair. */
  axis() {
    const { ctx, canvasW, canvasH } = this;
    const tw = canvasW / 200;
    const th = canvasH / 200;

    ctx.save();
    ctx.lineWidth = 2;
    ctx.strokeStyle = "#ed3a2680";
    ctx.beginPath();

    ctx.moveTo(tw * 100, 0);
    ctx.lineTo(tw * 100, canvasH);
    ctx.moveTo(0, th * 100);
    ctx.lineTo(canvasW, th * 100);

    ctx.stroke();
    ctx.restore();
  }

  /** Editor: background mesh grid. */
  meshGrid() {
    const { ctx, canvasW, canvasH } = this;
    const tw = canvasW / 200;
    const th = canvasH / 200;

    ctx.save();
    ctx.lineWidth = 2;
    ctx.strokeStyle = "#bbbbbb20";
    ctx.beginPath();

    let x1 = 0,
      x2 = tw * 5,
      y = 0;

    // Loops past the screen edges
    for (let i = -100; i <= 100; i += 10) {
      ctx.moveTo(x1, 0);
      ctx.lineTo(x1, canvasH);
      ctx.moveTo(x2, 0);
      ctx.lineTo(x2, canvasH);
      ctx.moveTo(0, y);
      ctx.lineTo(canvasW, y);

      x1 += tw * 10;
      x2 += tw * 10;
      y += th * 10;
    }
    ctx.stroke();
    ctx.restore();
  }

  /**
   * Editor: radial grid.
   * @param {object} centerNote - pattern.patterns[i], the note at the centre
   */
  radialGrid(centerNote) {
    const { ctx, canvasW } = this;
    const { cx, cy } = this.#getPos(centerNote.x, centerNote.y);

    ctx.save();
    ctx.strokeStyle = "#88888850";
    ctx.lineWidth = 2;

    for (let i = 1; i <= 10; i++) {
      ctx.beginPath();
      ctx.arc(cx, cy, (canvasW / 15) * i, 0, 2 * Math.PI);
      ctx.stroke();
    }

    ctx.restore();
  }

  /**
   * Editor: connector line between notes.
   * @param {object} prevNote - { x, y }
   * @param {object} currNote - { x, y }
   * @param {number} alpha - 0 ~ 1
   */
  noteConnector(prevNote, currNote, alpha) {
    const { ctx } = this;
    const { cx: x1, cy: y1 } = this.#getPos(prevNote.x, prevNote.y);
    const { cx: x2, cy: y2 } = this.#getPos(currNote.x, currNote.y);

    ctx.beginPath();
    ctx.strokeStyle = `rgba(255,255,255,${alpha})`;
    ctx.lineWidth = 3;
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.stroke();
  }

  /**
   * Editor: ghost of a note that already passed.
   * @param {object} note - { x, y, value, direction }
   * @param {number} alpha - opacity
   */
  noteShadow(note, alpha) {
    const { ctx } = this;
    const { x, y, value, direction } = note;
    const { cx, cy } = this.#getPos(x, y);

    let w = this.CONFIG.NOTE.WIDTH;

    ctx.save();
    ctx.translate(cx, cy);

    ctx.fillStyle = `rgba(255, 255, 255, ${alpha})`;

    // Type 0: Circle, Type 2: Hold
    if (value !== 1) {
      ctx.beginPath();
      ctx.arc(0, 0, w, 0, 2 * Math.PI);
      ctx.fill();
    }
    // Type 1: Arrow Note
    else {
      w = w * 0.9;
      const { PI_5, COS_36, SIN_36 } = Config.MATH;

      ctx.scale(direction, direction);

      ctx.beginPath();

      const tipX = w * COS_36;
      const tipY = -w * SIN_36;
      const tailY = -1.5 * w;

      ctx.moveTo(0, tailY);
      ctx.lineTo(tipX, tipY);
      ctx.arc(0, 0, w, -PI_5, PI_5 * 6);
      ctx.lineTo(0, tailY);

      ctx.fill();
    }

    ctx.restore();
  }
}
