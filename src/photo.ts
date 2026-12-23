// Crops an image file to a centred square and resizes it in a canvas, so the
// vault only ever stores small JPEGs (DESIGN.md §10.3). Works with anything
// the system web view can decode, including HEIC on macOS.

export const PHOTO_SIZE = 512;
export const THUMB_SIZE = 96;

type Source = { el: CanvasImageSource; width: number; height: number; close?: () => void };

// The app's CSP only allows `self` and `data:` images, so a blob: object URL
// can't be loaded into an <img> (that was the "format can't be read" bug).
// createImageBitmap decodes the file directly, honours EXIF orientation and
// needs no URL; the data: URL path is a fallback for decoders it lacks.
async function decode(file: Blob): Promise<Source> {
  if (typeof createImageBitmap === "function") {
    try {
      const bmp = await createImageBitmap(file);
      return { el: bmp, width: bmp.width, height: bmp.height, close: () => bmp.close() };
    } catch {
      // fall through
    }
  }
  const dataUrl = await new Promise<string>((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(r.result as string);
    r.onerror = () => reject(r.error);
    r.readAsDataURL(file);
  });
  const img = new Image();
  img.decoding = "async";
  img.src = dataUrl;
  await img.decode();
  return { el: img, width: img.naturalWidth, height: img.naturalHeight };
}

function squareJpeg(img: Source, size: number, quality: number): string {
  const side = Math.min(img.width, img.height);
  const sx = (img.width - side) / 2;
  // Bias portraits slightly upwards: faces are usually in the top half.
  const sy = Math.max(0, (img.height - side) / 2 - (img.height > img.width ? side * 0.12 : 0));
  const out = Math.min(size, side);
  const canvas = document.createElement("canvas");
  canvas.width = out;
  canvas.height = out;
  const ctx = canvas.getContext("2d")!;
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = "high";
  ctx.fillStyle = "#fff"; // transparent PNGs become white, not black
  ctx.fillRect(0, 0, out, out);
  ctx.drawImage(img.el, sx, sy, side, side, 0, 0, out, out);
  return canvas.toDataURL("image/jpeg", quality);
}

function finish(img: Source): { photo: string; thumb: string } {
  try {
    if (!img.width || !img.height) throw new Error("This image is empty.");
    return { photo: squareJpeg(img, PHOTO_SIZE, 0.85), thumb: squareJpeg(img, THUMB_SIZE, 0.85) };
  } finally {
    img.close?.();
  }
}

export async function preparePhoto(file: Blob): Promise<{ photo: string; thumb: string }> {
  if (file.type && !file.type.startsWith("image/")) throw new Error("That file isn't an image.");
  let img: Source;
  try {
    img = await decode(file);
  } catch {
    throw new Error("This image format can't be read. Try a JPEG, PNG, HEIC or WebP.");
  }
  return finish(img);
}

/**
 * Turns the reply of the `clipboard_image` command into a photo:
 * `[1, w u32le, h u32le, rgba...]` for copied pixels, `[2, file...]` for a
 * copied image file.
 */
export async function prepareClipboardPhoto(buf: ArrayBuffer): Promise<{ photo: string; thumb: string }> {
  const bytes = new Uint8Array(buf);
  if (bytes[0] === 2) return preparePhoto(new Blob([bytes.subarray(1)]));
  if (bytes[0] !== 1 || bytes.length < 9) throw new Error("The clipboard image can't be read.");
  const view = new DataView(buf);
  const width = view.getUint32(1, true);
  const height = view.getUint32(5, true);
  if (!width || !height || bytes.length < 9 + width * height * 4) throw new Error("The clipboard image can't be read.");
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const pixels = new Uint8ClampedArray(buf, 9, width * height * 4);
  canvas.getContext("2d")!.putImageData(new ImageData(pixels, width, height), 0, 0);
  return finish({ el: canvas, width, height });
}
