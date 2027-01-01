package net.decatron.look;

import java.util.ArrayList;
import java.util.List;

/** Acomoda un texto en su caja: parte los renglones y, si no entra, achica la letra. Nunca lo corta. */
public final class Lines {
    private static final float SMALLEST = .35f;

    /** Ancho de un texto en una letra y un tamaño. */
    public interface Measure { float width(Font font, float size, String text); }

    public record Font(String name, boolean bold) {}
    /** Un trozo del mismo color. */
    public record Run(String text, int color) {}
    public record Paragraph(List<Run> runs, Font font, float size, float lineHeight, float gap) {}
    /** Un renglón ya colocado; {@code top} se mide desde arriba del bloque. */
    public record Line(List<Run> runs, Font font, float size, float top, float height, float width) {}
    public record Block(List<Line> lines, float width, float height) {}

    private Lines() {}

    /** Con {@code wrap} en falso cada párrafo queda en un renglón (botones). */
    public static Block fit(List<Paragraph> text, float width, float height, boolean wrap, Measure m) {
        for (float scale = 1; ; scale = Math.max(SMALLEST, scale * .94f)) {
            boolean last = scale <= SMALLEST;
            Block b = place(text, width, scale, wrap, last, m);
            // El aire de arriba y abajo de las letras puede salirse de la caja
            float air = b.lines.isEmpty() ? 0 : b.lines.get(0).size * .35f;
            if (last || b.width <= width + .5f && b.height - air <= height) return b;
        }
    }

    private static Block place(List<Paragraph> text, float width, float scale, boolean wrap, boolean breakWords, Measure m) {
        List<Line> lines = new ArrayList<>();
        float y = 0, widest = 0;
        for (Paragraph p : text) {
            float size = p.size * scale, h = size * p.lineHeight;
            for (List<Run> runs : split(p, size, width, wrap, breakWords, m)) {
                float w = width(runs, p.font, size, m);
                lines.add(new Line(runs, p.font, size, y, h, w));
                widest = Math.max(widest, w);
                y += h;
            }
            y += p.gap * scale;
        }
        if (!text.isEmpty()) y -= text.get(text.size() - 1).gap * scale;
        return new Block(lines, widest, y);
    }

    private static float width(List<Run> runs, Font f, float size, Measure m) {
        float w = 0;
        for (Run r : runs) w += m.width(f, size, r.text);
        return w;
    }

    private static List<List<Run>> split(Paragraph p, float size, float width, boolean wrap, boolean breakWords, Measure m) {
        StringBuilder all = new StringBuilder();
        for (Run r : p.runs) all.append(r.text);
        String s = all.toString();
        List<List<Run>> out = new ArrayList<>();
        int start = 0;
        while (start <= s.length()) {
            int hard = s.indexOf('\n', start), end = hard < 0 ? s.length() : hard;
            int from = start;
            while (wrap && m.width(p.font, size, s.substring(from, end)) > width) {
                int cut = -1;
                for (int space = s.indexOf(' ', from + 1); space > 0 && space < end; space = s.indexOf(' ', space + 1)) {
                    if (m.width(p.font, size, s.substring(from, space)) > width) break;
                    cut = space;
                }
                int next = cut + 1;
                if (cut < 0) {
                    if (!breakWords) { int space = s.indexOf(' ', from + 1); if (space < 0 || space >= end) break; cut = space; next = space + 1; }
                    else {
                        cut = s.offsetByCodePoints(from, 1);
                        while (cut < end && m.width(p.font, size, s.substring(from, s.offsetByCodePoints(cut, 1))) <= width) cut = s.offsetByCodePoints(cut, 1);
                        next = cut;
                        if (cut >= end) break;
                    }
                }
                out.add(slice(p.runs, from, cut));
                from = next;
            }
            out.add(slice(p.runs, from, end));
            if (hard < 0) break;
            start = hard + 1;
        }
        return out;
    }

    /** Los trozos entre dos posiciones, con su color. */
    private static List<Run> slice(List<Run> runs, int from, int to) {
        List<Run> out = new ArrayList<>();
        int at = 0;
        for (Run r : runs) {
            int a = Math.max(from, at) - at, b = Math.min(to, at + r.text.length()) - at;
            if (a < b) out.add(new Run(r.text.substring(a, b), r.color));
            at += r.text.length();
        }
        return out;
    }
}
