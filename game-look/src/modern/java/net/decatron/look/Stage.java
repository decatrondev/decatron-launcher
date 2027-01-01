package net.decatron.look;

import com.mojang.blaze3d.platform.Window;
import java.net.URI;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import net.decatron.look.mixin.GraphicsAccessor;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.GuiPipeline;
import net.minecraft.client.gui.components.AbstractButton;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.MultiLineTextWidget;
import net.minecraft.client.gui.components.StringWidget;
import net.minecraft.client.gui.components.Tooltip;
import net.minecraft.client.gui.components.events.GuiEventListener;
import net.minecraft.client.gui.navigation.ScreenRectangle;
import net.minecraft.client.gui.render.TextureSetup;
import net.minecraft.client.gui.screens.ConfirmLinkScreen;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.gui.screens.LevelLoadingScreen;
import net.minecraft.client.gui.screens.LoadingOverlay;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.Style;
import net.minecraft.network.chat.contents.TranslatableContents;
import org.joml.Matrix3x2f;
import org.slf4j.LoggerFactory;

/**
 * Una pantalla del juego dibujada con el diseño de la serie. Los botones de Minecraft no se pierden: los del diseño
 * pulsan los originales y los que no tienen lugar quedan en «Más». Si algo falla, se vuelve a la pantalla de Minecraft.
 */
public final class Stage {
    /** Cada {@link Screen} guarda la suya. */
    public interface Owner {
        Stage decatronLook$stage();
        void decatronLook$add(AbstractWidget w);
        void decatronLook$remove(AbstractWidget w);
    }

    /** Una pantalla que a veces se deja como la de Minecraft. */
    public interface Sometimes { boolean decatronLook$vanilla(); }

    private static final int WHITE = 0xFFFFFF, MORE = -1, VERSION = -2;
    private static final long OPENED = System.currentTimeMillis();
    private static boolean broken;
    private static float mouse;
    private static long mouseAt;
    private static Design.Scene lastScene;
    private static long lastSeen, lastStart;

    private final Design.Scene scene;
    private final Design.Page page;
    private final Screen screen;
    private long start = -1;
    private Component status = Component.empty();
    private String version = "";
    private float progress;
    private final List<AbstractWidget> originals = new ArrayList<>(), leftover = new ArrayList<>();
    private final List<DesignButton> buttons = new ArrayList<>();

    // Medidas del cuadro que se está dibujando: todo en puntos reales de la pantalla
    private GuiGraphicsExtractor g;
    private float k, ox, oy, scale, fade = 1;
    private int width, height;
    private long now;
    private boolean touchOnly;

    private Stage(Design.Scene scene, Design.Page page, Screen screen) { this.scene = scene; this.page = page; this.screen = screen; }

    // ---- Qué pantalla es ----

    private static Design.Page page(Design.Scene s) {
        Look l = Look.get();
        return broken || l == null || l.design == null ? null : l.design.page(s);
    }

    /** Si esa pantalla la dibuja el diseño, lo del aspecto sencillo no va. */
    public static boolean has(Design.Scene s) { return page(s) != null; }

    /** {@code null}: se ve la de Minecraft. Solo las pantallas del juego, no las de otros mods que las extiendan. */
    public static Stage of(Screen s) {
        Design.Scene scene = s.getClass() == TitleScreen.class ? Design.Scene.MENU
            : s.getClass() == PauseScreen.class && ((PauseScreen) s).showsPauseMenu() ? Design.Scene.PAUSE
            : s.getClass() == ConnectScreen.class || s.getClass() == LevelLoadingScreen.class ? Design.Scene.CONNECTING
            : s.getClass() == DisconnectedScreen.class ? Design.Scene.DISCONNECTED : null;
        Design.Page p = scene == null ? null : page(scene);
        return p == null ? null : new Stage(scene, p, s);
    }

    public static Stage loading() {
        Design.Page p = page(Design.Scene.LOADING);
        return p == null ? null : new Stage(Design.Scene.LOADING, p, null);
    }

    public static boolean broken() { return broken; }

    /** Algo falló: desde ahora todo es de Minecraft, con sus botones de vuelta. */
    private void fail(Throwable e) {
        broken = true;
        LoggerFactory.getLogger("decatron-look").error("The series design could not be drawn; using the game's own screens", e);
        if (screen == null) return;
        Owner o = (Owner) screen;
        for (DesignButton b : buttons) o.decatronLook$remove(b);
        for (AbstractWidget w : originals) o.decatronLook$add(w);
    }

    // ---- Datos que pone el juego ----

    public void status(Component c) { status = c; }
    public void version(String s) { version = s; }

    // ---- Botones ----

    private static String key(AbstractWidget w) { return w.getMessage().getContents() instanceof TranslatableContents t ? t.getKey() : ""; }

    private static List<String> keys(String act) {
        return switch (act) {
            case "singleplayer" -> List.of("menu.singleplayer");
            case "multiplayer" -> List.of("menu.multiplayer");
            case "online" -> List.of("menu.online");
            case "options" -> List.of("menu.options");
            case "quit" -> List.of("menu.quit");
            case "resume" -> List.of("menu.returnToGame");
            case "advancements" -> List.of("gui.advancements");
            case "stats" -> List.of("gui.stats");
            case "disconnect" -> List.of("menu.disconnect", "menu.returnToMenu");
            case "cancel" -> List.of("gui.cancel");
            default -> List.of();
        };
    }

    /** Toma los botones que el juego (u otro mod) acaba de poner y coloca los del diseño. Casi siempre no hay nada que hacer. */
    private void sync() {
        boolean foreign = false;
        for (GuiEventListener c : screen.children()) if (c instanceof AbstractWidget && !(c instanceof DesignButton)) { foreign = true; break; }
        if (!foreign) return;
        Owner o = (Owner) screen;
        List<AbstractWidget> fresh = new ArrayList<>();
        for (GuiEventListener c : screen.children()) if (c instanceof AbstractWidget w && !(c instanceof DesignButton)) fresh.add(w);
        // Si el juego rehízo la pantalla ya no quedan botones nuestros; si otro mod agregó uno, se suma a los que había
        boolean rebuilt = screen.children().stream().noneMatch(c -> c instanceof DesignButton);
        GuiEventListener focused = screen.getFocused();
        if (rebuilt) originals.clear();
        originals.addAll(fresh);
        for (AbstractWidget w : fresh) o.decatronLook$remove(w);
        for (DesignButton b : buttons) o.decatronLook$remove(b);
        buttons.clear();
        place(o, focused);
    }

    private void place(Owner o, GuiEventListener focused) {
        List<AbstractWidget> free = new ArrayList<>(originals);
        // El título y el motivo ya los muestra el diseño
        free.removeIf(w -> w instanceof StringWidget || w instanceof MultiLineTextWidget);
        String lang = Minecraft.getInstance().options.languageCode, name = Look.get().name;
        boolean es = lang.startsWith("es");
        for (int i = 0; i < page.parts().size(); i++) {
            Design.Part p = page.parts().get(i);
            if (p.type() == Design.Type.SOCIAL) {
                for (int n = 0; n < p.items().size(); n++) {
                    Design.Item it = p.items().get(n);
                    add(o, new DesignButton(i, n, Component.literal(it.text().get(lang, name)), null, () -> ConfirmLinkScreen.confirmLinkNow(screen, URI.create(it.url()), false)));
                }
            } else if (p.type() == Design.Type.TEXT && p.bind().equals("version")) {
                AbstractButton credits = take(free, List.of("title.credits"));
                if (credits != null) add(o, new DesignButton(i, VERSION, credits.getMessage(), credits, null));
            } else if (p.type() == Design.Type.BUTTON) {
                String text = p.text().get(lang, name);
                List<String> wanted = keys(p.act());
                DesignButton b = null;
                if (!wanted.isEmpty()) {
                    AbstractButton original = take(free, wanted);
                    if (original == null) continue;   // esta vez el juego no lo ofrece
                    b = new DesignButton(i, 0, text.isEmpty() ? original.getMessage() : Component.literal(text), original, null);
                    if (focused == original) screen.setFocused(b);
                } else if (p.act().equals("back")) {
                    take(free, List.of("gui.toMenu", "gui.toTitle"));
                    b = new DesignButton(i, 0, Component.literal(text), null, () -> Minecraft.getInstance().gui.setScreen(new TitleScreen()));
                } else if (p.act().equals("play") || p.act().equals("reconnect")) {
                    b = new DesignButton(i, 0, Component.literal(text), null, this::connect);
                    b.active = Server.address != null && Minecraft.getInstance().allowsMultiplayer();
                    if (!b.active) b.setTooltip(Tooltip.create(Component.literal(es ? "Abre el juego con «Jugar» desde el launcher para entrar a la serie." : "Open the game with “Play” from the launcher to join the series.")));
                }
                if (b != null) add(o, b);
            }
        }
        leftover.clear();
        leftover.addAll(free);
        if (!leftover.isEmpty()) {
            Component more = Component.literal(es ? "Más" : "More");
            add(o, new DesignButton(page.parts().size(), MORE, more, null, () -> Minecraft.getInstance().gui.setScreen(new MoreScreen(screen, more, List.copyOf(leftover)))));
        }
    }

    private void add(Owner o, DesignButton b) { buttons.add(b); o.decatronLook$add(b); }

    private static AbstractButton take(List<AbstractWidget> free, List<String> keys) {
        for (AbstractWidget w : free) if (w instanceof AbstractButton b && keys.contains(key(w))) { free.remove(w); return b; }
        return null;
    }

    private void connect() {
        Minecraft mc = Minecraft.getInstance();
        ServerData data = new ServerData(Look.get().name, Server.address, ServerData.Type.OTHER);
        ConnectScreen.startConnecting(new TitleScreen(), mc, ServerAddress.parseString(Server.address), data, false, null);
    }

    // ---- Dibujo ----

    private void begin(GuiGraphicsExtractor graphics) {
        Window w = Minecraft.getInstance().getWindow();
        g = graphics; scale = Math.max(1, w.getGuiScale()); width = w.getWidth(); height = w.getHeight();
        k = Math.min((float) width / Design.WIDTH, (float) height / Design.HEIGHT);
        ox = (width - Design.WIDTH * k) / 2; oy = (height - Design.HEIGHT * k) / 2;
        now = System.currentTimeMillis();
        if (start < 0 && !touchOnly) {
            // «Conectando» y «Cargando el terreno» son dos pantallas del juego y una sola del diseño: no vuelve a aparecer
            start = lastScene == scene && now - lastSeen < 3000 ? lastStart : now;
        }
        if (!touchOnly) { lastScene = scene; lastSeen = now; lastStart = start; }
    }

    /** Detrás de los botones. {@code vanilla}: lo que dibuja el juego, que en la pausa deja ver el mundo. */
    public void background(GuiGraphicsExtractor graphics, Runnable vanilla) {
        if (broken) { vanilla.run(); return; }
        try {
            sync();
            begin(graphics);
            if (scene == Design.Scene.PAUSE) { vanilla.run(); g.nextStratum(); shade(); return; }
            back(page.back());
        } catch (RuntimeException | LinkageError e) { fail(e); }
    }

    /** El fondo del menú detrás de las demás pantallas del juego (opciones, idiomas…). */
    public static boolean behind(GuiGraphicsExtractor graphics) {
        Design.Page p = page(Design.Scene.MENU);
        if (p == null) return false;
        Stage s = new Stage(Design.Scene.MENU, p, null);
        try {
            s.start = OPENED;
            s.touchOnly = true;
            s.begin(graphics);
            s.touchOnly = false;
            s.back(p.back());
            Pictures.sweep(false);
            return true;
        } catch (RuntimeException | LinkageError e) { s.fail(e); return false; }
    }

    private void shade() { rect(0, 0, width, height, 0, page.back().shade()); }

    /** Lo oscurecido va en el color de cada capa: se ve igual que un velo negro encima y se pinta una vez menos toda la pantalla. */
    private void back(Design.Back b) {
        boolean painted = false;
        int tint = Colors.mix(WHITE, 0, b.shade());
        float cover = Math.max((float) width / Design.WIDTH, (float) height / Design.HEIGHT) * (b.move() == Design.Move.ZOOM ? Motion.zoom(now - start) : 1);
        float target = !touchOnly && b.move() == Design.Move.PARALLAX && g.mouseX() >= 0 ? Math.max(-.5f, Math.min(.5f, g.mouseX() * scale / width - .5f)) : 0;
        if (!touchOnly) { mouse = Motion.follow(mouse, target, Math.min(1000, now - mouseAt)); mouseAt = now; }
        int n = 0;
        for (Design.Layer l : b.layers()) {
            Look.Image i = Look.get().image(l.src(), true);
            if (i == null) continue;
            float w = l.w() * cover, h = l.h() * cover;
            Pictures.Picture p = Pictures.image(i, Math.round(l.w() * cover / Motion.zoom(now - start)), 1, 1, 1, false);
            n++;
            if (!p.ready() || touchOnly) continue;
            float x = width / 2f + (l.x() - Design.WIDTH / 2f - mouse * 2 * l.depth()) * cover, y = height / 2f + (l.y() - Design.HEIGHT / 2f) * cover;
            float[] c = Look.cover(i, Math.round(w), Math.round(h));
            float a = Math.min(1, (now - p.since) / 250f);
            // La primera capa casi siempre tapa todo: entonces no hace falta el color de base ni mezclarla
            boolean whole = n == 1 && p.opaque && a * fade >= 1 && x <= 0 && y <= 0 && x + w >= width && y + h >= height;
            if (!painted && !whole) rect(0, 0, width, height, Colors.mix(b.color(), 0, b.shade()), 1);
            painted = true;
            send(whole ? GuiPipeline.OPAQUE_TEXTURED_BACKGROUND : GuiPipeline.TEXTURED, p.setup, new float[] {x / scale, y / scale, (x + w) / scale, (y + h) / scale, c[0], c[2], c[1], c[3]}, new int[] {argb(tint, a)}, 1, x, y, x + w, y + h);
        }
        if (touchOnly) return;
        if (!painted) rect(0, 0, width, height, Colors.mix(b.color(), 0, b.shade()), 1);
        if (b.particles() != Motion.Particles.NONE) particles(b.particles(), Colors.mix(b.particles().color, 0, b.shade()));
    }

    private void particles(Motion.Particles kind, int color) {
        float cover = Math.max((float) width / Design.WIDTH, (float) height / Design.HEIGHT);
        float[] at = new float[Motion.PARTICLES * 8], p = new float[4];
        int[] colors = new int[Motion.PARTICLES];
        for (int i = 0; i < Motion.PARTICLES; i++) {
            Motion.particle(kind, i, now - start + 60_000, p);
            float x = Math.round(width / 2f + (p[0] - Design.WIDTH / 2f) * cover), y = Math.round(height / 2f + (p[1] - Design.HEIGHT / 2f) * cover), side = Math.max(1, Math.round(p[2] * cover));
            at[i * 8] = x / scale; at[i * 8 + 1] = y / scale; at[i * 8 + 2] = (x + side) / scale; at[i * 8 + 3] = (y + side) / scale;
            colors[i] = argb(color, p[3]);
        }
        send(GuiPipeline.DEFAULT, TextureSetup.noTexture(), at, colors, colors.length, 0, 0, width, height);
    }

    /** Las partes, en su orden; los botones del juego ya están colocados encima. */
    public void parts(GuiGraphicsExtractor graphics) {
        if (broken) return;
        try {
            begin(graphics);
            draw();
            Pictures.sweep(false);
        } catch (RuntimeException | LinkageError e) { fail(e); }
    }

    /** Carga del juego: todo junto, con la opacidad que lleve al irse. */
    public boolean loading(GuiGraphicsExtractor graphics, float progress, float fade) {
        try {
            begin(graphics);
            this.progress = progress; this.fade = fade;
            back(page.back());
            draw();
            prepare(graphics, Server.address != null ? Design.Scene.CONNECTING : Design.Scene.MENU);
            return true;
        } catch (RuntimeException | LinkageError e) { fail(e); return false; }
    }

    /** Deja lista una pantalla antes de que haga falta, sin dibujarla. */
    private static void prepare(GuiGraphicsExtractor graphics, Design.Scene next) {
        Design.Page p = page(next);
        if (p == null) return;
        Stage s = new Stage(next, p, null);
        s.touchOnly = true;
        s.begin(graphics);
        s.start = s.now;
        s.back(p.back());
        s.draw();
    }

    /** Al crear la ventana: las imágenes de la carga empiezan a leerse antes del primer cuadro. */
    public static void prefetch() {
        try { prepare(null, Design.Scene.LOADING); } catch (RuntimeException | LinkageError e) { new Stage(Design.Scene.LOADING, null, null).fail(e); }
    }

    public static void enterWorld() { Pictures.sweep(true); }

    private void draw() {
        long ms = now - start;
        int shown = 0, b = 0;
        for (int i = 0; i < page.parts().size(); i++) {
            Design.Part p = page.parts().get(i);
            float a = touchOnly ? 1 : Motion.alpha(p.anim(), ms, shown), x = ox + (p.x() + Motion.slide(p.anim(), ms, shown)) * k, y = oy + p.y() * k, w = p.w() * k, h = p.h() * k;
            shown++;
            switch (p.type()) {
                case TEXT -> {
                    for (; b < buttons.size() && buttons.get(b).order == i; b++) bounds(buttons.get(b), x, y, w, h);
                    text(p, x, y, w, h, a);
                }
                case IMAGE -> image(p, x, y, w, h, a, ms);
                case PANEL -> {
                    box(p, x, y, w, h, p.fill(), a * .87f, p.radius());
                    List<Lines.Paragraph> lines = new ArrayList<>();
                    for (Design.Item it : p.items()) lines.add(paragraph(List.of(new Lines.Run(words(it.text()), it.color())), "Inter", it.bold(), it.size() * k, 1.35f, it.size() * .3f * k));
                    block(lines, x + 30 * k, y + 26 * k, w - 60 * k, h - 46 * k, Design.Align.LEFT, false, true, 0, a);
                }
                case BAR -> {
                    rounded(x, y, w, h, h / 2, 0, a * .5f);
                    float done = Math.max(h, w * Math.max(0, Math.min(1, progress)));
                    rounded(x, y, done, h, h / 2, p.fill(), a);
                }
                case MOJANG -> mojang(x, y, w, h, a);
                case SOCIAL -> {
                    int n = p.items().size();
                    float gap = 16 * k, each = (w - gap * (n - 1)) / n;
                    for (int q = 0; q < n; q++) {
                        DesignButton t = b < buttons.size() && buttons.get(b).order == i ? buttons.get(b++) : null;
                        button(p, t, words(p.items().get(q).text()), x + q * (each + gap), y, each, h, "Inter", true, 26, .87f, Design.Style.FILL, Design.Align.CENTER, a);
                    }
                }
                case BUTTON -> {
                    DesignButton t = b < buttons.size() && buttons.get(b).order == i ? buttons.get(b++) : null;
                    if (t == null && !touchOnly) { shown--; continue; }
                    String s = words(p.text());
                    button(p, t, s.isEmpty() && t != null ? t.getMessage().getString() : s, x, y, w, h, p.font(), p.bold(), p.size(), 1, p.style(), p.align(), a);
                }
            }
        }
        if (b < buttons.size()) more(buttons.get(b), ms, shown);
    }

    /** «Más» toma el estilo del último botón del diseño. */
    private void more(DesignButton t, long ms, int order) {
        Design.Part like = null;
        for (Design.Part p : page.parts()) if (p.type() == Design.Type.BUTTON) like = p;
        if (like == null) like = PLAIN;
        button(like, t, t.getMessage().getString(), ox + 1680 * k, oy + 1004 * k, 200 * k, 52 * k, like.font(), like.bold(), Math.min(26, like.size()), 1, like.style(), Design.Align.CENTER, Motion.alpha(Design.Anim.FADE, ms, order));
    }

    private static final Design.Part PLAIN = new Design.Part(Design.Type.BUTTON, 0, 0, 200, 52, Design.Anim.NONE, Design.Words.NONE, "", "Inter", false, 26, WHITE, Design.Align.CENTER, false,
        0x1B202B, WHITE, 6, Design.Style.FILL, "", null, 1, 1, 100, List.of());

    private void bounds(DesignButton t, float x, float y, float w, float h) {
        int x0 = Math.round(x / scale), y0 = Math.round(y / scale);
        t.setRectangle(Math.max(1, Math.round((x + w) / scale) - x0), Math.max(1, Math.round((y + h) / scale) - y0), x0, y0);
    }

    private String words(Design.Words w) { return w.get(Minecraft.getInstance().options.languageCode, Look.get().name); }

    private void button(Design.Part p, DesignButton t, String label, float x, float y, float w, float h, String font, boolean bold, float size, float solid, Design.Style style, Design.Align align, float a) {
        float glow = 0;
        boolean off = false, keyboard = false;
        if (t != null) {
            t.follow();
            if (!t.isVisible()) return;
            bounds(t, x, y, w, h);
            off = !t.active;
            t.glow = Motion.follow(t.glow, t.isHighlighted() && !off ? 1 : 0, 1000f / Math.max(10, Minecraft.getInstance().getFps()) * 3);
            glow = t.glow;
            keyboard = t.isFocused() && t.isHighlighted() && !t.isHovered();
        }
        if (off) a *= .45f;
        x += 8 * k * glow;
        int fill = Colors.lighter(p.fill(), .25f * glow);
        float line = 10 * k;
        if (keyboard) rounded(x - 4 * k, y - 4 * k, w + 8 * k, h + 8 * k, (p.radius() + 4) * k, WHITE, a);
        switch (style) {
            case FILL -> box(p, x, y, w, h, fill, a * solid, p.radius());
            case BLOCK -> {
                if (!keyboard) rect(x - 4 * k, y - 4 * k, x + w + 4 * k, y + h + 4 * k, 0, a * .6f);
                rect(x, y, x + w, y + h, fill, a);
                rect(x, y, x + w, y + 6 * k, WHITE, a * .33f);
                rect(x, y + h - 8 * k, x + w, y + h, 0, a * .4f);
            }
            case LINE -> {
                rect(x, y, x + w, y + h, fill, a * (.6f + .2f * glow));
                rect(x, y, x + line, y + h, Colors.lighter(p.line(), .25f * glow), a);
            }
        }
        float side = align == Design.Align.LEFT && style == Design.Style.LINE ? 40 * k : Math.min(30 * k, w * .12f);
        block(List.of(paragraph(List.of(new Lines.Run(label, p.color())), font, bold, size * k, 1.1f, 0)), x + side, y, w - side - Math.min(30 * k, w * .12f), h, align, true, false, 0, a);
    }

    private void box(Design.Part p, float x, float y, float w, float h, int color, float a, float radius) { rounded(x, y, w, h, radius * k, color, a); }

    private void text(Design.Part p, float x, float y, float w, float h, float a) {
        List<Lines.Run> runs = switch (p.bind()) {
            case "status" -> runs(status, p.color());
            case "reason" -> {
                List<Lines.Run> r = new ArrayList<>();
                if (screen != null) r.add(new Lines.Run(screen.getTitle().getString() + "\n", p.color()));
                for (AbstractWidget o : originals) if (o instanceof MultiLineTextWidget) r.addAll(runs(o.getMessage(), p.color()));
                yield r;
            }
            case "version" -> List.of(new Lines.Run(version, p.color()));
            default -> List.of(new Lines.Run(words(p.text()), p.color()));
        };
        block(List.of(paragraph(runs, p.font(), p.bold(), p.size() * k, 1.1f, 0)), x, y, w, h, p.align(), true, true, p.shadow() ? 7 * k : 0, a);
    }

    /** El texto del juego con sus colores. */
    private static List<Lines.Run> runs(Component c, int color) {
        List<Lines.Run> out = new ArrayList<>();
        c.visitWithoutResult((style, s) -> {
            out.add(new Lines.Run(s.replaceAll("§.", "").replace("\r", ""), style.getColor() == null ? color : style.getColor().getValue()));
            return Optional.empty();
        }, Style.EMPTY);
        return out;
    }

    private static Lines.Paragraph paragraph(List<Lines.Run> runs, String font, boolean bold, float size, float lineHeight, float gap) {
        return new Lines.Paragraph(runs, new Lines.Font(font, bold), size, lineHeight, gap);
    }

    /** Un texto ya dibujado. Si la letra no tiene algún signo (cirílico, chino…), sale con la de Minecraft. */
    private void block(List<Lines.Paragraph> text, float x, float y, float w, float h, Design.Align align, boolean middle, boolean wrap, float shadow, float a) {
        boolean empty = true;
        for (Lines.Paragraph p : text) for (Lines.Run r : p.runs()) if (!r.text().isBlank()) empty = false;
        if (empty || w < 4) return;
        String key = text + "|" + Math.round(w) + "|" + Math.round(h) + "|" + align + middle + wrap + Math.round(shadow);
        Pictures.Picture p = Pictures.get(key, scene == Design.Scene.PAUSE, () -> {
            if (!Letters.covers(text)) return null;
            Lines.Block b = Lines.fit(text, w, h, wrap, Letters::width);
            Letters.Drawn d = Letters.draw(b, w, align, shadow);
            return middle ? new Letters.Drawn(d.image(), d.x(), d.y() + Math.round((h - b.height()) / 2)) : d;
        });
        if (touchOnly) return;
        if (p.missing()) { plain(text, x, y, w, h, align, middle, a); return; }
        if (!p.ready()) return;
        int px = Math.round(x) + p.x, py = Math.round(y) + p.y;
        picture(p, px, py, px + p.width, py + p.height, 0, 0, 1, 1, WHITE, a);
    }

    private void plain(List<Lines.Paragraph> text, float x, float y, float w, float h, Design.Align align, boolean middle, float a) {
        if (scene == Design.Scene.LOADING || a * fade < .05f) return;   // la letra del juego aún no está
        var font = Minecraft.getInstance().font;
        StringBuilder all = new StringBuilder();
        for (Lines.Paragraph p : text) { if (!all.isEmpty()) all.append('\n'); for (Lines.Run r : p.runs()) all.append(r.text()); }
        float s = Math.max(1, Math.round(text.get(0).size() / 9)) / scale;
        var lines = font.split(Component.literal(all.toString()), Math.max(20, (int) (w / scale / s)));
        float top = y / scale + (middle ? (h / scale - lines.size() * 9 * s) / 2 : 0);
        g.pose().pushMatrix();
        g.pose().scale(s, s);
        for (int i = 0; i < lines.size(); i++) {
            float free = w / scale / s - font.width(lines.get(i));
            g.text(font, lines.get(i), Math.round(x / scale / s + (align == Design.Align.LEFT ? 0 : free / (align == Design.Align.CENTER ? 2 : 1))), Math.round(top / s) + i * 9, argb(text.get(0).runs().get(0).color(), a));
        }
        g.pose().popMatrix();
    }

    private void image(Design.Part p, float x, float y, float w, float h, float a, long ms) {
        Look.Image i = Look.get().image(p.src(), true);
        if (i == null) return;
        int columns = p.columns(), rows = (p.frames() + columns - 1) / columns;
        float iw = (float) i.width() / columns, ih = (float) i.height() / rows, s = Math.min(w / iw, h / ih);
        Pictures.Picture t = Pictures.image(i, Math.round(iw * s), Math.round(ih * s), columns, rows, scene == Design.Scene.PAUSE);
        if (!t.ready() || touchOnly) return;
        int f = Motion.frame(p.frames(), p.frameMs(), ms);
        // Medio punto hacia adentro: que no se cuele el cuadro de al lado
        float du = p.frames() > 1 ? .5f / t.width : 0, dv = p.frames() > 1 ? .5f / t.height : 0;
        float u = (float) (f % columns) / columns, v = (float) (f / columns) / rows, x0 = x + (w - iw * s) / 2, y0 = y + (h - ih * s) / 2;
        picture(t, x0, y0, x0 + iw * s, y0 + ih * s, u + du, v + dv, u + 1f / columns - du, v + 1f / rows - dv, WHITE, a * Math.min(1, (now - t.since) / 200f));
    }

    /** El logo de Mojang Studios, el del juego y sin deformarlo. */
    private void mojang(float x, float y, float w, float h, float a) {
        if (touchOnly) return;
        int lh = Math.round(Math.min(h, w / 4)), half = lh * 2, cx = Math.round(x + w / 2), top = Math.round(y + (h - lh) / 2), color = argb(WHITE, a);
        g.pose().pushMatrix();
        g.pose().scale(1 / scale, 1 / scale);
        g.blit(GuiPipeline.MOJANG_LOGO, LoadingOverlay.MOJANG_STUDIOS_LOGO_LOCATION, cx - half, top, -.0625f, 0, half, lh, 120, 60, 120, 120, color);
        g.blit(GuiPipeline.MOJANG_LOGO, LoadingOverlay.MOJANG_STUDIOS_LOGO_LOCATION, cx, top, .0625f, 60, half, lh, 120, 60, 120, 120, color);
        g.pose().popMatrix();
    }

    // ---- Lo básico ----

    private int argb(int color, float a) { return Math.round(Math.max(0, Math.min(1, a * fade)) * 255) << 24 | color & WHITE; }

    private void rect(float x0, float y0, float x1, float y1, int color, float a) {
        if (touchOnly || a <= 0 || x1 <= x0 || y1 <= y0) return;
        x0 = Math.round(x0); y0 = Math.round(y0); x1 = Math.round(x1); y1 = Math.round(y1);
        send(GuiPipeline.DEFAULT, TextureSetup.noTexture(), new float[] {x0 / scale, y0 / scale, x1 / scale, y1 / scale, 0, 0, 0, 0}, new int[] {argb(color, a)}, 1, x0, y0, x1, y1);
    }

    private void picture(Pictures.Picture p, float x0, float y0, float x1, float y1, float u0, float v0, float u1, float v1, int color, float a) {
        if (a <= 0) return;
        send(GuiPipeline.TEXTURED, p.setup, new float[] {x0 / scale, y0 / scale, x1 / scale, y1 / scale, u0, v0, u1, v1}, new int[] {argb(color, a)}, 1, x0, y0, x1, y1);
    }

    /** Rectángulo de esquinas redondas: un círculo estirado en nueve trozos. */
    private void rounded(float x, float y, float w, float h, float radius, int color, float a) {
        int r = Math.round(Math.min(radius, Math.min(w, h) / 2));
        if (r < 1) { rect(x, y, x + w, y + h, color, a); return; }
        Pictures.Picture p = Pictures.get("circle@" + r, scene == Design.Scene.PAUSE, () -> circle(r));
        if (touchOnly || a <= 0 || !p.ready()) return;
        x = Math.round(x); y = Math.round(y); w = Math.round(w); h = Math.round(h);
        float[] xs = {x, x + r, x + w - r, x + w}, ys = {y, y + r, y + h - r, y + h}, us = {0, .5f, .5f, 1}, at = new float[72];
        int[] colors = new int[9];
        int n = 0;
        for (int i = 0; i < 3; i++) for (int j = 0; j < 3; j++) {
            if (xs[j + 1] <= xs[j] || ys[i + 1] <= ys[i]) continue;
            at[n * 8] = xs[j] / scale; at[n * 8 + 1] = ys[i] / scale; at[n * 8 + 2] = xs[j + 1] / scale; at[n * 8 + 3] = ys[i + 1] / scale;
            at[n * 8 + 4] = us[j]; at[n * 8 + 5] = us[i]; at[n * 8 + 6] = us[j + 1]; at[n * 8 + 7] = us[i + 1];
            colors[n++] = argb(color, a);
        }
        send(GuiPipeline.TEXTURED, p.setup, at, colors, n, x, y, x + w, y + h);
    }

    private static Letters.Drawn circle(int r) {
        com.mojang.blaze3d.platform.NativeImage i = new com.mojang.blaze3d.platform.NativeImage(r * 2, r * 2, false);
        for (int y = 0; y < r * 2; y++) for (int x = 0; x < r * 2; x++) {
            double d = Math.hypot(x + .5 - r, y + .5 - r);
            i.setPixel(x, y, (int) Math.round(Math.max(0, Math.min(1, r - d + .5)) * 255) << 24 | WHITE);
        }
        return new Letters.Drawn(i, 0, 0);
    }

    private void send(GuiPipeline pipeline, TextureSetup setup, float[] at, int[] colors, int n, float x0, float y0, float x1, float y1) {
        if (n == 0) return;
        int bx = (int) Math.floor(x0 / scale), by = (int) Math.floor(y0 / scale);
        ScreenRectangle bounds = new ScreenRectangle(bx, by, (int) Math.ceil(x1 / scale) - bx, (int) Math.ceil(y1 / scale) - by);
        ((GraphicsAccessor) g).decatronLook$state().addGuiElement(new Quads(pipeline, setup, new Matrix3x2f(g.pose()), at, colors, n, bounds));
    }
}
