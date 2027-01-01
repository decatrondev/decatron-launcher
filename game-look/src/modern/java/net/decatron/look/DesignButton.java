package net.decatron.look;

import net.decatron.look.mixin.WidgetAccessor;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractButton;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;

/**
 * Un botón del diseño. El dibujo lo hace {@link Stage}; esto pone el teclado, el narrador y el ratón del juego.
 * Si reemplaza a un botón de Minecraft, al pulsarlo se pulsa ese: hace exactamente lo mismo.
 */
final class DesignButton extends AbstractButton {
    /** Posición en la página: {@code order} de la parte y, en las redes, cuál enlace. */
    final int order, item;
    private final AbstractButton original;
    private final Runnable run;
    /** Brillo al señalarlo, de 0 a 1. */
    float glow;

    DesignButton(int order, int item, Component label, AbstractButton original, Runnable run) {
        super(0, 0, 1, 1, label);
        this.order = order; this.item = item; this.original = original; this.run = run;
    }

    void follow() { if (original != null) { active = original.active; visible = original.isVisible(); } }
    void place(int width, int height, int x, int y) { setRectangle(width, height, x, y); }
    boolean lit() { return isHighlighted(); }

    @Override public void onPress(InputWithModifiers input) { if (original != null) original.onPress(input); else run.run(); }
    @Override protected void extractContents(GuiGraphicsExtractor g) {}

    @Override protected void extractTooltipForNextRenderPass(GuiGraphicsExtractor g) {
        if (original == null) super.extractTooltipForNextRenderPass(g);
        else ((WidgetAccessor) (AbstractWidget) original).decatronLook$tooltip()
            .refreshTooltipForNextRenderPass(g, g.mouseX(), g.mouseY(), isHovered(), isFocused(), getRectangle());
    }

    @Override protected void updateWidgetNarration(NarrationElementOutput out) { defaultButtonNarrationText(out); }
}
