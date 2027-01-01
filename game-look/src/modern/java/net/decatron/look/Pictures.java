package net.decatron.look;

import com.mojang.blaze3d.platform.NativeImage;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.textures.FilterMode;
import java.io.InputStream;
import java.nio.file.Files;
import java.util.HashMap;
import java.util.Iterator;
import java.util.Map;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import net.minecraft.client.gui.render.TextureSetup;
import net.minecraft.client.renderer.texture.TextureResources;

/**
 * Las imágenes que están en la tarjeta gráfica. Se preparan en otro hilo y el juego nunca las espera: mientras tanto se
 * ve el color de fondo. Lo que deja de usarse se libera solo. Todo esto se llama desde el hilo que dibuja.
 */
final class Pictures {
    private static final long UNUSED_MS = 5000;
    private static final Map<String, Picture> ALL = new HashMap<>();
    private static ExecutorService workers;
    private static long bytes, peak;

    static final class Picture {
        private Future<Letters.Drawn> pending;
        private TextureResources texture;
        private long used;
        private final boolean keep;
        TextureSetup setup;
        /** Desde cuándo se puede dibujar. */
        long since;
        int width, height, x, y;
        /** Sin nada transparente: se puede dibujar sin mezclar con lo de atrás. */
        boolean opaque;
        private Picture(boolean keep) { this.keep = keep; }
        boolean ready() { return texture != null; }
        /** Falló o no tiene nada: no hay que esperarla. */
        boolean missing() { return texture == null && pending == null; }
    }

    private Pictures() {}

    /** {@code keep}: es de la pausa y se queda al entrar al mundo. */
    static Picture get(String key, boolean keep, Callable<Letters.Drawn> make) {
        long now = System.currentTimeMillis();
        Picture p = ALL.get(key);
        if (p == null) {
            ALL.put(key, p = new Picture(keep));
            if (workers == null) workers = Executors.newFixedThreadPool(2, r -> { Thread t = new Thread(r, "Decatron Look"); t.setDaemon(true); return t; });
            p.pending = workers.submit(make);
        }
        p.used = now;
        if (p.pending != null && p.pending.isDone()) upload(key, p, now);
        return p;
    }

    private static void upload(String key, Picture p, long now) {
        Future<Letters.Drawn> f = p.pending;
        p.pending = null;
        try {
            Letters.Drawn d = f.get();
            if (d == null) return;
            try (NativeImage i = d.image()) {
                p.texture = TextureResources.from2dImage(() -> "decatron-look", i, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.LINEAR));
                p.setup = TextureSetup.singleTexture(p.texture.textureView(), p.texture.sampler());
                p.width = i.getWidth(); p.height = i.getHeight(); p.x = d.x(); p.y = d.y(); p.since = now; p.opaque = d.opaque();
                bytes += 4L * p.width * p.height;
                peak = Math.max(peak, bytes);
            }
        } catch (Exception e) {
            // Una imagen dañada es como si no estuviera
        }
    }

    /** Una imagen de la carpeta, reducida a la mitad las veces que haga falta si se va a ver mucho más chica. */
    static Picture image(Look.Image source, int needWidth, int needHeight, int columns, int rows, boolean keep) {
        int level = 0;
        while (level < 4 && (source.width() / columns >> level) % 2 == 0 && (source.height() / rows >> level) % 2 == 0
            && source.width() / columns >> level + 1 >= needWidth && source.height() / rows >> level + 1 >= needHeight) level++;
        int halves = level;
        return get(source.file().getFileName() + "@" + level, keep, () -> {
            NativeImage i;
            try (InputStream in = Files.newInputStream(source.file())) { i = NativeImage.read(in); }
            for (int n = 0; n < halves; n++) try (NativeImage big = i) { i = half(big); }
            return new Letters.Drawn(i, 0, 0, opaque(i));
        });
    }

    private static boolean opaque(NativeImage i) {
        for (int y = 0; y < i.getHeight(); y++) for (int x = 0; x < i.getWidth(); x++) if (i.getPixel(x, y) >>> 24 != 255) return false;
        return true;
    }

    private static NativeImage half(NativeImage in) {
        int w = Math.max(1, in.getWidth() / 2), h = Math.max(1, in.getHeight() / 2);
        NativeImage out = new NativeImage(w, h, false);
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
            int a = 0, r = 0, g = 0, b = 0;
            for (int n = 0; n < 4; n++) {
                int c = in.getPixel(Math.min(x * 2 + (n & 1), in.getWidth() - 1), Math.min(y * 2 + (n >> 1), in.getHeight() - 1)), q = c >>> 24;
                a += q; r += (c >> 16 & 255) * q; g += (c >> 8 & 255) * q; b += (c & 255) * q;
            }
            out.setPixel(x, y, a == 0 ? 0 : (a + 2) / 4 << 24 | r / a << 16 | g / a << 8 | b / a);
        }
        return out;
    }

    /** Libera lo que nadie usa; al entrar al mundo, todo menos lo de la pausa. */
    static void sweep(boolean world) {
        long now = System.currentTimeMillis();
        for (Iterator<Picture> it = ALL.values().iterator(); it.hasNext(); ) {
            Picture p = it.next();
            if (world ? p.keep : now - p.used < UNUSED_MS) continue;
            if (p.pending != null) {
                if (!p.pending.isDone()) continue;
                try { Letters.Drawn d = p.pending.get(); if (d != null) d.image().close(); } catch (Exception e) { /* falló: nada que cerrar */ }
            }
            if (p.texture != null) { p.texture.close(); bytes -= 4L * p.width * p.height; }
            it.remove();
        }
    }

    /** Memoria de imágenes ahora y la mayor que hubo. Para medir. */
    static long[] memory() { return new long[] {bytes, peak}; }
}
