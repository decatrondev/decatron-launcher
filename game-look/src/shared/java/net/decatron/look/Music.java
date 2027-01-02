package net.decatron.look;

import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.sounds.SoundSource;
import org.slf4j.LoggerFactory;

/**
 * La canción de la serie en las pantallas del juego. La reproduce Minecraft como música suya: respeta sus volúmenes. Mientras no hay
 * mundo, la música del menú de Minecraft no suena; al entrar, la canción baja sola y sigue la del juego. Si algo falla, queda sin ella.
 */
public final class Music {
    public static final String SPACE = "decatron_look";
    private static final float RISE = 1000, FALL = 2000;
    private static boolean off, owned, inWorld;
    /** La pantalla del diseño en la que se está; {@code null} jugando. */
    private static Design.Scene place = Design.Scene.MENU;
    private static Tune playing;
    private static float gain;
    private static long last, tried;

    private Music() {}

    private static Design.Song song() {
        Look l = Look.get();
        Design d = off || l == null || l.song() == null ? null : l.design();
        return d == null ? null : d.song();
    }

    static float gain() { return gain; }

    public static InputStream open() throws IOException { return Files.newInputStream(Look.get().song()); }

    public static void tick() {
        Design.Song s = song();
        if (s == null) return;
        try { tick(Minecraft.getInstance(), s); } catch (RuntimeException | LinkageError e) {
            off = true;
            LoggerFactory.getLogger("decatron-look").error("The series music could not be played; going on without it", e);
        }
    }

    private static void tick(Minecraft mc, Design.Song s) {
        long now = System.currentTimeMillis(), passed = Math.max(0, Math.min(200, now - last));
        last = now;
        place = place(mc.level != null, Game.screen());
        boolean heard = !Look.get().silent() && volume(mc, SoundSource.MASTER) > 0 && volume(mc, SoundSource.MUSIC) > 0;
        boolean want = place != null && s.scenes().contains(place) && heard;
        // En un mundo propio el juego pausa todos los sonidos un momento después de abrir la pausa: la canción empieza detrás
        if (want && place == Design.Scene.PAUSE && mc.hasSingleplayerServer() && !mc.getSingleplayerServer().isPublished() && !mc.isPaused()) want = false;

        boolean owns = owns(mc);
        if (owns && !owned) mc.getMusicManager().stopPlaying();
        owned = owns;

        if (playing != null && !mc.getSoundManager().isActive(playing)) playing = null;   // se recargaron los sonidos o cambió la salida de audio
        if (want && playing == null && now - tried > 1000) {
            tried = now;
            gain = mc.isPaused() ? 1 : 0;
            if (mc.level == null) Game.fullMusic();
            Tune t = new Tune(s.volume());
            mc.getSoundManager().play(t);
            if (mc.getSoundManager().isActive(t)) playing = t;
        }
        if (playing == null) return;
        gain = Math.max(0, Math.min(1, gain + (want ? passed / RISE : -passed / FALL)));
        if (!want && (gain <= 0 || !heard)) {
            mc.getSoundManager().stop(playing);
            playing = null;
        }
    }

    private static float volume(Minecraft mc, SoundSource s) { return mc.options.getSoundSourceVolume(s); }

    /** Las pantallas sin diseño (opciones, idiomas…) siguen con la de antes. */
    private static Design.Scene place(boolean world, Screen screen) {
        Design.Scene s = screen == null ? null : Game.scene(screen);
        if (!world) {
            inWorld = false;
            return s != null ? s : place == null || place == Design.Scene.PAUSE ? Design.Scene.MENU : place;
        }
        if (screen == null) { inWorld = true; return null; }
        // Ya jugando, «cargando el terreno» es un cambio de dimensión
        return s == null || inWorld && s == Design.Scene.CONNECTING ? place : s;
    }

    private static boolean owns(Minecraft mc) {
        Design.Song s = song();
        return s != null && (mc.level == null || playing != null || place == Design.Scene.PAUSE && s.scenes().contains(place) && !Look.get().silent());
    }

    /** La música de Minecraft espera. */
    public static boolean instead() { return owns(Minecraft.getInstance()); }

    /** Al cargar el mundo el juego corta todos los sonidos de golpe: la canción se salva y baja sola. */
    public static boolean keep() {
        if (off || playing == null) return false;
        Minecraft mc = Minecraft.getInstance();
        for (SoundSource s : SoundSource.values()) if (s != SoundSource.MUSIC) mc.getSoundManager().stop(null, s);
        return true;
    }
}
