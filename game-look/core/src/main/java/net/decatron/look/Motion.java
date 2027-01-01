package net.decatron.look;

/** Todo lo que se mueve, como función del reloj (milisegundos): sin video, sin guardar nada entre cuadros. */
public final class Motion {
    public static final int PARTICLES = 110;
    private static final float ZOOM = .09f, ZOOM_MS = 24000;

    public enum Particles {
        NONE(0), DUST(0xCFE0FF), SNOW(0xFFFFFF), EMBERS(0xFF7A2E);
        public final int color;
        Particles(int color) { this.color = color; }
    }

    private Motion() {}

    /** Acercamiento lento: va y vuelve entre 1 y 1,09. */
    public static float zoom(long ms) { return 1 + ZOOM * (1 - (float) Math.cos(Math.PI * (ms % (long) (2 * ZOOM_MS)) / ZOOM_MS)) / 2; }

    /** Cuánto falta para llegar, acercándose igual de rápido con cualquier número de cuadros por segundo. */
    public static float follow(float from, float to, float ms) { return to + (from - to) * (float) Math.exp(-Math.max(0, ms) / 160); }

    /** Opacidad de una parte que entra; {@code order} es su turno (50 ms entre una y otra). */
    public static float alpha(Design.Anim a, long ms, int order) { return a == Design.Anim.NONE ? 1 : ease((ms - order * 50L) / (a == Design.Anim.FADE ? 800f : 700f)); }

    /** Cuánto le falta a la derecha para estar en su sitio, en puntos del lienzo. */
    public static float slide(Design.Anim a, long ms, int order) { return a == Design.Anim.SLIDE ? -90 * (1 - ease((ms - order * 50L) / 700f)) : 0; }

    static float ease(float t) { float q = 1 - Math.max(0, Math.min(1, t)); return 1 - q * q * q; }

    /** Partícula {@code i}: x, y, lado (puntos del lienzo) y opacidad. */
    public static void particle(Particles p, int i, long ms, float[] out) {
        float v = .4f + random(i, 1), side = 3 + random(i, 2) * 6;
        double t = ms / 1000.0;
        float speed = switch (p) { case SNOW -> v * 72; case EMBERS -> v * -78; default -> v * -18; };
        float y = (random(i, 3) * 1100 + (float) (speed * t % 1100)) % 1100;
        out[0] = random(i, 4) * Design.WIDTH - 21.6f * (float) Math.cos(t / .9 + side * 9);
        out[1] = (y < 0 ? y + 1100 : y) - 15;
        out[2] = p == Particles.SNOW ? side * 1.4f : side;
        out[3] = p == Particles.SNOW ? .8f : .35f + .35f * (float) Math.sin(t / .5 + random(i, 5) * 6.283);
    }

    /** Cuadro de un GIF que toca ahora. */
    public static int frame(int frames, int frameMs, long ms) { return frames <= 1 ? 0 : (int) (ms / Math.max(20, frameMs) % frames); }

    private static float random(int i, int salt) {
        int h = i * 0x9E3779B1 + salt * 0x85EBCA6B;
        h = (h ^ h >>> 15) * 0x2C1B3C6D; h = (h ^ h >>> 12) * 0x297A2D39; h ^= h >>> 15;
        return (h >>> 8) / (float) (1 << 24);
    }
}
