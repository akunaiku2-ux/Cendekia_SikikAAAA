package app.cendekia.ui

import android.net.Uri

/**
 * Route constants and builders shared by every screen (kept in its own file so screens
 * never depend on the navigation host implementation).
 */
object Routes {
    const val SEARCH = "search"
    const val DATA = "data"
    const val LIBRARY = "library"
    const val WRITE = "write"
    const val TOOLS = "tools"
    const val DETAIL = "detail/{id}"
    const val READER = "reader/{itemId}"
    const val SETTINGS = "settings"
    const val NOTES = "notes"
    const val MATRIX = "matrix/{projectId}"
    const val THESIS = "thesis/{projectId}"
    const val CHECKLIST = "checklist/{checklistId}"
    const val CHECKLISTS = "checklists"
    const val OPPS = "opportunities"

    fun detail(id: String) = "detail/${Uri.encode(id)}"
    fun reader(itemId: Long) = "reader/$itemId"
    fun matrix(projectId: Long) = "matrix/$projectId"
    fun thesis(projectId: Long) = "thesis/$projectId"
    fun checklist(id: Long) = "checklist/$id"
}
