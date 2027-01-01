package net.decatron.look;

import java.util.List;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.components.StringWidget;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;

/** «Más»: los botones de Minecraft y de otros mods que el diseño no coloca. Son los mismos, solo cambian de lugar. */
final class MoreScreen extends Screen {
    private final Screen parent;
    private final List<AbstractWidget> widgets;

    MoreScreen(Screen parent, Component title, List<AbstractWidget> widgets) {
        super(title);
        this.parent = parent; this.widgets = widgets;
    }

    @Override protected void init() {
        addRenderableWidget(new StringWidget((width - font.width(title)) / 2, 14, font.width(title), 9, title, font));
        int rows = Math.max(1, (height - 76) / 24), columns = (widgets.size() + rows - 1) / rows, cell = Math.min(204, (width - 8) / Math.max(1, columns));
        for (int i = 0; i < widgets.size(); i++) {
            AbstractWidget w = widgets.get(i);
            int x = width / 2 - columns * cell / 2 + i / rows * cell + 2, y = 34 + i % rows * 24;
            w.setPosition(x, y);
            // Los que son solo un dibujo llevan su nombre al lado
            if (w.getWidth() < 60) addRenderableWidget(new StringWidget(x + w.getWidth() + 8, y + 6, cell - w.getWidth() - 16, 9, w.getMessage(), font).setMaxWidth(cell - w.getWidth() - 16));
            else w.setWidth(cell - 4);
            addRenderableWidget(w);
        }
        addRenderableWidget(Button.builder(CommonComponents.GUI_BACK, b -> onClose()).bounds(width / 2 - 100, height - 30, 200, 20).build());
    }

    @Override public void onClose() { minecraft.gui.setScreen(parent); }
    @Override public boolean isPauseScreen() { return parent.isPauseScreen(); }
}
