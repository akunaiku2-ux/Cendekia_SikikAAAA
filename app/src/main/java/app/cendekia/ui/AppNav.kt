@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)
@file:Suppress("Deprecation", "UnusedImport")

package app.cendekia.ui

import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.BarChart
import androidx.compose.material.icons.outlined.Bookmarks
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
import app.cendekia.AppViewModel
import app.cendekia.R
import app.cendekia.ui.screens.ChecklistScreen
import app.cendekia.ui.screens.ChecklistsScreen
import app.cendekia.ui.screens.DataScreen
import app.cendekia.ui.screens.DetailScreen
import app.cendekia.ui.screens.LibraryScreen
import app.cendekia.ui.screens.MatrixScreen
import app.cendekia.ui.screens.NotesScreen
import app.cendekia.ui.screens.OpportunitiesScreen
import app.cendekia.ui.screens.ReaderScreen
import app.cendekia.ui.screens.SearchScreen
import app.cendekia.ui.screens.SettingsScreen
import app.cendekia.ui.screens.ThesisScreen
import app.cendekia.ui.screens.ToolsScreen
import app.cendekia.ui.screens.WriteScreen

private data class Tab(val route: String, val label: Int, val icon: androidx.compose.ui.graphics.vector.ImageVector)

private val tabs = listOf(
    Tab(Routes.SEARCH, R.string.tab_search, Icons.Outlined.Search),
    Tab(Routes.DATA, R.string.tab_data, Icons.Outlined.BarChart),
    Tab(Routes.LIBRARY, R.string.tab_library, Icons.Outlined.Bookmarks),
    Tab(Routes.WRITE, R.string.tab_write, Icons.Outlined.Edit),
    Tab(Routes.TOOLS, R.string.tab_tools, Icons.Outlined.Tune),
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AppNav(vm: AppViewModel) {
    val nav = rememberNavController()
    val backStack by nav.currentBackStackEntryAsState()
    val currentRoute = backStack?.destination?.route
    val showBar = tabs.any { it.route == currentRoute }

    Scaffold(
        bottomBar = {
            if (showBar) {
                NavigationBar {
                    tabs.forEach { tab ->
                        NavigationBarItem(
                            selected = currentRoute == tab.route,
                            onClick = {
                                nav.navigate(tab.route) {
                                    popUpTo(nav.graph.findStartDestination().id) { saveState = true }
                                    launchSingleTop = true
                                    restoreState = true
                                }
                            },
                            icon = { Icon(tab.icon, contentDescription = stringResource(tab.label)) },
                            label = { Text(stringResource(tab.label)) },
                        )
                    }
                }
            }
        },
    ) { padding ->
        NavHost(
            navController = nav,
            startDestination = Routes.SEARCH,
            modifier = Modifier.padding(padding),
        ) {
            composable(Routes.SEARCH) {
                SearchScreen(nav, vm)
            }
            composable(Routes.DATA) { DataScreen(nav) }
            composable(Routes.LIBRARY) { LibraryScreen(nav, vm) }
            composable(Routes.WRITE) { WriteScreen(nav) }
            composable(Routes.TOOLS) { ToolsScreen(nav, vm) }
            composable(
                route = Routes.DETAIL,
                arguments = listOf(navArgument("id") { type = NavType.StringType }),
            ) { entry ->
                DetailScreen(nav, entry.arguments?.getString("id").orEmpty(), vm)
            }
            composable(
                route = Routes.READER,
                arguments = listOf(navArgument("itemId") { type = NavType.LongType }),
            ) { entry ->
                ReaderScreen(nav, entry.arguments?.getLong("itemId") ?: 0L)
            }
            composable(Routes.SETTINGS) { SettingsScreen(nav, vm) }
            composable(Routes.NOTES) { NotesScreen(nav) }
            composable(
                route = Routes.MATRIX,
                arguments = listOf(navArgument("projectId") { type = NavType.LongType }),
            ) { entry -> MatrixScreen(nav, entry.arguments?.getLong("projectId") ?: 0L) }
            composable(
                route = Routes.THESIS,
                arguments = listOf(navArgument("projectId") { type = NavType.LongType }),
            ) { entry -> ThesisScreen(nav, entry.arguments?.getLong("projectId") ?: 0L) }
            composable(
                route = Routes.CHECKLIST,
                arguments = listOf(navArgument("checklistId") { type = NavType.LongType }),
            ) { entry -> ChecklistScreen(nav, entry.arguments?.getLong("checklistId") ?: 0L) }
            composable(Routes.OPPS) { OpportunitiesScreen(nav) }
            composable(Routes.CHECKLISTS) { ChecklistsScreen(nav) }
        }
    }
}
