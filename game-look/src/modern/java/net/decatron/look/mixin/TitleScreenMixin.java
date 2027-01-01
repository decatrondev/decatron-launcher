package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

import net.minecraft.client.gui.components.Button;
import net.minecraft.network.chat.Component;

/** El menú principal. Sin diseño, los botones y el logo del juego siguen y se agregan la serie y volver a su servidor. */
@Mixin(TitleScreen.class)
abstract class TitleScreenMixin extends Screen {
    private TitleScreenMixin() { super(null); }

    @Inject(method = "init", at = @At("TAIL"))
    private void decatronLook$back(CallbackInfo ci) {
        String address = Server.address;
        if (Look.get() == null || Stage.has(Design.Scene.MENU) || address == null || !minecraft.allowsMultiplayer()) return;
        boolean es = minecraft.options.languageCode.startsWith("es");
        addRenderableWidget(Button.builder(Component.literal(es ? "Volver a la serie" : "Back to the series"), b -> Game.connect(this, Look.get().name, address)).bounds(width / 2 - 100, height / 4 + 24, 200, 20).build());
    }

    @Inject(method = "extractRenderState", at = @At("TAIL"))
    private void decatronLook$line(GuiGraphicsExtractor g, CallbackInfo ci) {
        if (!Stage.has(Design.Scene.MENU)) Draw.line(new Canvas(g), font, -1, 18, 24, width / 2 - 20);
    }

    /** Con diseño, el logo, la frase amarilla, los avisos y la versión no van: lo que hace falta ya lo muestra él. */
    @Inject(method = "extractRenderState", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/components/LogoRenderer;extractRenderState(Lnet/minecraft/client/gui/GuiGraphicsExtractor;IF)V"), cancellable = true)
    private void decatronLook$only(GuiGraphicsExtractor g, CallbackInfo ci) {
        if (((Stage.Owner) this).decatronLook$stage() != null) ci.cancel();
    }
}
