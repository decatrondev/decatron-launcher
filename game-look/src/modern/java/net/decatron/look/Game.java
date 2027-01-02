package net.decatron.look;

import java.net.URI;
import java.util.List;
import java.util.Optional;
import java.util.function.BiConsumer;
import net.minecraft.SharedConstants;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.StringWidget;
import net.minecraft.client.gui.screens.ConfirmLinkScreen;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.gui.screens.LevelLoadingScreen;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.client.resources.language.I18n;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.Style;

/** Lo que se le pide a Minecraft y cambia de nombre según la versión. */
public final class Game {
    private Game() {}

    /** Qué escena del diseño le toca a esa pantalla del juego. */
    static Design.Scene scene(Screen s) {
        return s.getClass() == TitleScreen.class ? Design.Scene.MENU
            : s.getClass() == PauseScreen.class && ((PauseScreen) s).showsPauseMenu() ? Design.Scene.PAUSE
            : s.getClass() == ConnectScreen.class || s.getClass() == LevelLoadingScreen.class ? Design.Scene.CONNECTING
            : s.getClass() == DisconnectedScreen.class ? Design.Scene.DISCONNECTED : null;
    }

    static Screen screen() { return Minecraft.getInstance().gui.screen(); }

    /** Algunos biomas bajan la música del juego y así se queda al salir del mundo. */
    static void fullMusic() { Minecraft.getInstance().getSoundManager().updateCategoryVolume(net.minecraft.sounds.SoundSource.MUSIC, 1); }

    static void show(Screen s) { Minecraft.getInstance().gui.setScreen(s); }

    static Screen more(Screen parent, Component title, List<AbstractWidget> widgets) { return new MoreScreen(parent, title, widgets); }

    static StringWidget label(int x, int y, int width, Component text, Font font) { return new StringWidget(x, y, width, 9, text, font).setMaxWidth(width); }

    static void openLink(Screen from, String url) { ConfirmLinkScreen.confirmLinkNow(from, URI.create(url), false); }

    public static void connect(Screen parent, String name, String address) {
        ConnectScreen.startConnecting(parent, Minecraft.getInstance(), ServerAddress.parseString(address), new ServerData(name, address, ServerData.Type.OTHER), false, null);
    }

    static String version() {
        return "Minecraft " + SharedConstants.getCurrentVersion().name() + (Minecraft.checkModStatus().shouldReportAsModified() ? I18n.get("menu.modded") : "");
    }

    static void visit(Component c, BiConsumer<Style, String> run) {
        c.visitWithoutResult((style, s) -> { run.accept(style, s); return Optional.empty(); }, Style.EMPTY);
    }
}
