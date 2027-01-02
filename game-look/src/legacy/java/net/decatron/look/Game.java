package net.decatron.look;

import java.util.List;
import java.util.Optional;
import java.util.function.BiConsumer;
import net.minecraft.SharedConstants;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.StringWidget;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.ProgressScreen;
import net.minecraft.client.gui.screens.ReceivingLevelScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.resources.language.I18n;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.Style;

/** Lo que se le pide a Minecraft y cambia de nombre según la versión. */
public final class Game {
    private Game() {}

    /** Qué escena del diseño le toca a esa pantalla del juego. */
    static Design.Scene scene(Screen s) {
        return s.getClass() == TitleScreen.class ? Design.Scene.MENU
            : s.getClass() == PauseScreen.class ? Design.Scene.PAUSE
            : s.getClass() == ConnectScreen.class || s.getClass() == ReceivingLevelScreen.class || s.getClass() == ProgressScreen.class ? Design.Scene.CONNECTING
            : s.getClass() == DisconnectedScreen.class ? Design.Scene.DISCONNECTED : null;
    }

    static Screen screen() { return Minecraft.getInstance().screen; }

    static void fullMusic() {}

    static void show(Screen s) { Minecraft.getInstance().setScreen(s); }

    static Screen more(Screen parent, Component title, List<AbstractWidget> widgets) { return Old.more(parent, title, widgets); }

    static StringWidget label(int x, int y, int width, Component text, Font font) {
        return new StringWidget(x, y, width, 9, Component.literal(font.plainSubstrByWidth(text.getString(), width)), font).alignLeft();
    }

    static void openLink(Screen from, String url) { Old.openLink(from, url); }

    public static void connect(Screen parent, String name, String address) { Old.connect(parent, name, address); }

    static String version() {
        return "Minecraft " + SharedConstants.getCurrentVersion().getName() + (Minecraft.checkModStatus().shouldReportAsModified() ? I18n.get("menu.modded") : "");
    }

    static void visit(Component c, BiConsumer<Style, String> run) {
        c.visit((style, s) -> { run.accept(style, s); return Optional.empty(); }, Style.EMPTY);
    }
}
