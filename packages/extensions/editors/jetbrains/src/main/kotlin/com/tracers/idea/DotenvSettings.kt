package com.tracers.idea

import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.components.PersistentStateComponent
import com.intellij.openapi.components.State
import com.intellij.openapi.components.Storage

@State(name = "DotenvSettings", storages = [Storage("dotenv.xml")])
class DotenvSettings : PersistentStateComponent<DotenvSettings> {
    var validationEnabled: Boolean = true
    var completionEnabled: Boolean = true

    override fun getState(): DotenvSettings = this
    override fun loadState(state: DotenvSettings) {
        validationEnabled = state.validationEnabled
        completionEnabled = state.completionEnabled
    }

    companion object {
        private val instance: DotenvSettings
            get() = ApplicationManager.getApplication().getService(DotenvSettings::class.java)

        var validationEnabled: Boolean
            get() = instance.validationEnabled
            set(value) {
                instance.validationEnabled = value
            }

        var completionEnabled: Boolean
            get() = instance.completionEnabled
            set(value) {
                instance.completionEnabled = value
            }
    }
}
