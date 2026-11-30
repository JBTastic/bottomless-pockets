package io.github.jbtastic.bottomlesspockets.client.compat;

import io.github.jbtastic.bottomlesspockets.BottomlessPockets;
import io.github.jbtastic.bottomlesspockets.client.Sidebar;
import java.util.Collection;
import mezz.jei.api.IModPlugin;
import mezz.jei.api.gui.handlers.IGlobalGuiHandler;
import mezz.jei.api.registration.IGuiHandlerRegistration;
import net.minecraft.client.renderer.Rect2i;
import net.minecraft.resources.Identifier;

/** JEI (optional): keeps JEI's item list out of the sidebar's area. Only loaded when JEI is installed. */
public class JeiCompat implements IModPlugin {
	@Override
	public Identifier getPluginUid() {
		return Identifier.fromNamespaceAndPath(BottomlessPockets.MOD_ID, "jei");
	}

	@Override
	public void registerGuiHandlers(IGuiHandlerRegistration registration) {
		registration.addGlobalGuiHandler(new IGlobalGuiHandler() {
			@Override
			public Collection<Rect2i> getGuiExtraAreas() {
				return Sidebar.exclusionAreas();
			}
		});
	}
}
