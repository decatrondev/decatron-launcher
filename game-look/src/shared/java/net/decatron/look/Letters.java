package net.decatron.look;

import static org.lwjgl.stb.STBTruetype.*;

import com.mojang.blaze3d.platform.NativeImage;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.lwjgl.stb.STBTTFontinfo;
import org.lwjgl.system.MemoryUtil;

/** Las letras del diseño. Cada texto se dibuja una vez, al tamaño exacto de la pantalla, y queda como una imagen. */
final class Letters {
    private static final Map<Lines.Font, Face> FACES = new ConcurrentHashMap<>();
    private static final Face MISSING = new Face(null, null, 0, 0);

    private record Face(STBTTFontinfo info, ByteBuffer file, int ascent, int descent) {
        boolean has(int c) { return info != null && stbtt_FindGlyphIndex(info, c) != 0; }
    }

    /** La imagen y dónde va su esquina respecto a la del bloque, en puntos de la pantalla. */
    record Drawn(NativeImage image, int x, int y, boolean opaque) {
        Drawn(NativeImage image, int x, int y) { this(image, x, y, false); }
    }

    private Letters() {}

    private static Face face(Lines.Font f) { return FACES.computeIfAbsent(f, Letters::load); }

    private static Face load(Lines.Font f) {
        Path p = Look.get().font(f.name(), f.bold());
        if (p == null) return MISSING;
        try {
            byte[] b = Files.readAllBytes(p);
            // Se queda en memoria mientras el juego esté abierto: unos 70 KB por letra
            ByteBuffer file = MemoryUtil.memAlloc(b.length).put(b).flip();
            STBTTFontinfo info = STBTTFontinfo.malloc();
            if (!stbtt_InitFont(info, file)) { info.free(); MemoryUtil.memFree(file); return MISSING; }
            int[] up = new int[1], down = new int[1], gap = new int[1];
            stbtt_GetFontVMetrics(info, up, down, gap);
            return new Face(info, file, up[0], down[0]);
        } catch (IOException e) {
            return MISSING;
        }
    }

    /** La letra pedida o, si no tiene ese signo, Inter. {@code null} si ninguna lo tiene. */
    private static Face face(Lines.Font f, int c) {
        Face own = face(f);
        if (own.has(c)) return own;
        Face inter = face(new Lines.Font("Inter", f.bold()));
        return inter.has(c) ? inter : null;
    }

    static boolean covers(Iterable<Lines.Paragraph> text) {
        for (Lines.Paragraph p : text) for (Lines.Run r : p.runs())
            if (!r.text().codePoints().allMatch(c -> Character.isWhitespace(c) || face(p.font(), c) != null)) return false;
        return true;
    }

    static float width(Lines.Font f, float size, String s) {
        float x = 0;
        int[] advance = new int[1], left = new int[1];
        int before = 0;
        Face last = null;
        for (int i = 0; i < s.length(); i += Character.charCount(s.codePointAt(i))) {
            int c = s.codePointAt(i);
            Face face = face(f, c);
            if (face == null) continue;
            float k = stbtt_ScaleForMappingEmToPixels(face.info, size);
            int glyph = stbtt_FindGlyphIndex(face.info, c);
            if (last == face) x += k * stbtt_GetGlyphKernAdvance(face.info, before, glyph);
            stbtt_GetGlyphHMetrics(face.info, glyph, advance, left);
            x += k * advance[0];
            before = glyph; last = face;
        }
        return x;
    }

    /** Dibuja el bloque alineado en {@code boxWidth}; la sombra es como la de la maqueta: abajo y difusa. */
    static Drawn draw(Lines.Block b, float boxWidth, Design.Align align, float shadow) {
        int pad = Math.round(shadow * 2.5f) + 2, over = b.lines().isEmpty() ? 0 : Math.round(b.lines().get(0).size() * .3f) + pad;
        float left = align == Design.Align.LEFT ? 0 : (boxWidth - b.width()) / (align == Design.Align.CENTER ? 2 : 1);
        int ox = (int) Math.floor(left) - over, oy = -over;
        int w = (int) Math.ceil(b.width()) + 2 * over, h = (int) Math.ceil(b.height()) + 2 * over;
        if ((long) w * h > 16_000_000) throw new IllegalArgumentException("texto demasiado grande");
        byte[] mask = new byte[w * h];
        int[] color = new int[w * h];
        int[] x0 = new int[1], y0 = new int[1], x1 = new int[1], y1 = new int[1], advance = new int[1], bearing = new int[1];
        for (Lines.Line l : b.lines()) {
            Face main = face(l.font());
            if (main.info == null) main = face(new Lines.Font("Inter", l.font().bold()));
            if (main.info == null) continue;
            float k = stbtt_ScaleForMappingEmToPixels(main.info, l.size());
            int base = Math.round(l.top() + (l.height() - (main.ascent - main.descent) * k) / 2 + main.ascent * k) - oy;
            float x = (align == Design.Align.LEFT ? 0 : (boxWidth - l.width()) / (align == Design.Align.CENTER ? 2 : 1)) - ox;
            int before = 0;
            Face last = null;
            for (Lines.Run r : l.runs()) for (int i = 0; i < r.text().length(); i += Character.charCount(r.text().codePointAt(i))) {
                int c = r.text().codePointAt(i);
                Face f = face(l.font(), c);
                if (f == null) continue;
                float s = stbtt_ScaleForMappingEmToPixels(f.info, l.size());
                int glyph = stbtt_FindGlyphIndex(f.info, c);
                if (last == f) x += s * stbtt_GetGlyphKernAdvance(f.info, before, glyph);
                int px = (int) Math.floor(x);
                stbtt_GetGlyphBitmapBoxSubpixel(f.info, glyph, s, s, x - px, 0, x0, y0, x1, y1);
                int gw = x1[0] - x0[0], gh = y1[0] - y0[0];
                if (gw > 0 && gh > 0) {
                    ByteBuffer glyphs = MemoryUtil.memAlloc(gw * gh);
                    try {
                        stbtt_MakeGlyphBitmapSubpixel(f.info, glyphs, gw, gh, gw, s, s, x - px, 0, glyph);
                        for (int y = 0; y < gh; y++) for (int q = 0; q < gw; q++) {
                            int tx = px + x0[0] + q, ty = base + y0[0] + y, a = glyphs.get(y * gw + q) & 255;
                            if (a == 0 || tx < 0 || ty < 0 || tx >= w || ty >= h) continue;
                            int at = ty * w + tx;
                            if (a > (mask[at] & 255)) { mask[at] = (byte) a; color[at] = r.color(); }
                        }
                    } finally { MemoryUtil.memFree(glyphs); }
                }
                stbtt_GetGlyphHMetrics(f.info, glyph, advance, bearing);
                x += s * advance[0];
                before = glyph; last = f;
            }
        }
        return new Drawn(compose(mask, color, w, h, shadow), ox, oy);
    }

    private static NativeImage compose(byte[] mask, int[] color, int w, int h, float shadow) {
        byte[] dark = shadow <= 0 ? null : mask;
        for (int i = 0; dark != null && i < 2; i++) dark = blur(blur(dark, w, h, Math.round(shadow), true), w, h, Math.round(shadow), false);
        int down = Math.round(shadow * .57f);
        NativeImage out = new NativeImage(w, h, false);
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
            int at = y * w + x;
            float a = (mask[at] & 255) / 255f, s = dark == null || y < down ? 0 : (dark[at - down * w] & 255) / 255f * .73f, all = a + s * (1 - a), k = all == 0 ? 0 : a / all;
            int c = color[at];
            // Sin sombra, el color sigue hasta el borde para que no se vea un filo negro
            Texture.set(out, x, y, Math.round(all * 255) << 24 | Math.round((c >> 16 & 255) * k) << 16 | Math.round((c >> 8 & 255) * k) << 8 | Math.round((c & 255) * k));
        }
        return out;
    }

    private static byte[] blur(byte[] in, int w, int h, int r, boolean across) {
        if (r < 1) return in;
        byte[] out = new byte[in.length];
        int lines = across ? h : w, length = across ? w : h, step = across ? 1 : w, next = across ? w : 1;
        for (int l = 0; l < lines; l++) {
            int start = l * next, sum = 0;
            for (int i = 0; i < Math.min(r, length); i++) sum += in[start + i * step] & 255;
            for (int i = 0; i < length; i++) {
                if (i + r < length) sum += in[start + (i + r) * step] & 255;
                out[start + i * step] = (byte) (sum / (2 * r + 1));
                if (i - r >= 0) sum -= in[start + (i - r) * step] & 255;
            }
        }
        return out;
    }
}
