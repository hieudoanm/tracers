package com.tracers.idea

import com.intellij.openapi.options.Configurable
import com.intellij.openapi.options.ConfigurationException
import com.intellij.ui.components.JBCheckBox
import com.intellij.util.ui.FormBuilder
import java.awt.BorderLayout
import javax.swing.JComponent
import javax.swing.JPanel

class DotenvSettingsConfigurable : Configurable {
    private val validationCheckBox =
        JBCheckBox("Validate dotenv files", DotenvSettings.validationEnabled)
    private val completionCheckBox =
        JBCheckBox("Complete environment variable names", DotenvSettings.completionEnabled)
    private var panel: JPanel? = null

    override fun getDisplayName() = "Tracers Dotenv"

    override fun createComponent(): JComponent {
        val form = FormBuilder.createFormBuilder()
            .addComponent(validationCheckBox)
            .addComponent(completionCheckBox)
            .addComponentFillVertically(JPanel(), 0)
            .panel
        panel = JPanel(BorderLayout()).apply { add(form, BorderLayout.NORTH) }
        return panel!!
    }

    override fun isModified(): Boolean =
        validationCheckBox.isSelected != DotenvSettings.validationEnabled ||
            completionCheckBox.isSelected != DotenvSettings.completionEnabled

    @Throws(ConfigurationException::class)
    override fun apply() {
        DotenvSettings.validationEnabled = validationCheckBox.isSelected
        DotenvSettings.completionEnabled = completionCheckBox.isSelected
    }

    override fun reset() {
        validationCheckBox.isSelected = DotenvSettings.validationEnabled
        completionCheckBox.isSelected = DotenvSettings.completionEnabled
    }

    override fun disposeUIResources() {
        panel = null
    }
}
