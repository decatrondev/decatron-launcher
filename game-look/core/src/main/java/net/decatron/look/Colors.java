package net.decatron.look;

/** El color de la serie, ajustado para que siempre se lea. Colores {@code 0xRRGGBB}. */
public final class Colors {
    private static final int WHITE = 0xFFFFFF;

    private Colors() {}

    static int parse(String s) {
        return s != null && s.matches("#[0-9a-fA-F]{6}") ? Integer.parseInt(s.substring(1), 16) : -1;
    }

    /** Fondo de la carga: el mismo tono, tan oscuro como haga falta para el logo blanco de Mojang. */
    public static int backdrop(int accent) {
        for (int i = 10; i > 0; i--) { int c = mix(0, accent, i / 20f); if (contrast(c, WHITE) >= 9) return c; }
        return 0;
    }

    /** Barra de carga: el color de la serie, aclarado si se pierde en ese fondo. */
    public static int bar(int accent) {
        int back = backdrop(accent);
        for (int i = 0; i < 20; i++) { int c = mix(accent, WHITE, i / 20f); if (contrast(c, back) >= 4.5) return c; }
        return WHITE;
    }

    /** Entre {@code a} (0) y {@code b} (1). */
    public static int mix(int a, int b, float t) {
        int r = 0;
        for (int s = 16; s >= 0; s -= 8) { int x = a >> s & 255, y = b >> s & 255; r |= Math.round(x + (y - x) * t) << s; }
        return r;
    }

    /** El mismo color con más luz, para el botón señalado. */
    public static int lighter(int c, float by) {
        int r = 0;
        for (int s = 16; s >= 0; s -= 8) { int v = c >> s & 255; r |= Math.min(255, Math.round(v * (1 + by) + 24 * by)) << s; }
        return r;
    }

    static double contrast(int a, int b) {
        double x = light(a) + .05, y = light(b) + .05;
        return Math.max(x, y) / Math.min(x, y);
    }

    private static double light(int c) { return .2126 * part(c >> 16 & 255) + .7152 * part(c >> 8 & 255) + .0722 * part(c & 255); }

    private static double part(int v) { double x = v / 255.0; return x <= .04045 ? x / 12.92 : Math.pow((x + .055) / 1.055, 2.4); }
}
