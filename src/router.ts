import { createRouter, createWebHashHistory } from "vue-router";
import DashboardView from "./views/DashboardView.vue";
import LogsView from "./views/LogsView.vue";
import PathsView from "./views/PathsView.vue";
import PhpView from "./views/PhpView.vue";
import SettingsView from "./views/SettingsView.vue";
import SitesView from "./views/SitesView.vue";
import SupervisorJobView from "./views/SupervisorJobView.vue";
import SupervisorNewView from "./views/SupervisorNewView.vue";
import SupervisorView from "./views/SupervisorView.vue";

export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", name: "dashboard", component: DashboardView, meta: { title: "Dashboard" } },
    { path: "/sites", name: "sites", component: SitesView, meta: { title: "Sites" } },
    { path: "/paths", name: "paths", component: PathsView, meta: { title: "Paths" } },
    { path: "/php", name: "php", component: PhpView, meta: { title: "PHP" } },
    {
      // No component of its own: the children render in place and keep the menu item active.
      // Jobs live under jobs/ so a job named "new" can't clash with the form.
      path: "/supervisor",
      children: [
        { path: "", name: "supervisor", component: SupervisorView, meta: { title: "Supervisor" } },
        { path: "new", name: "supervisor-new", component: SupervisorNewView, meta: { title: "New Supervisor job" } },
        {
          path: "jobs/:job",
          name: "supervisor-job",
          component: SupervisorJobView,
          props: true,
          meta: { title: "Supervisor job" },
        },
      ],
    },
    { path: "/logs", name: "logs", component: LogsView, meta: { title: "Logs" } },
    { path: "/settings", name: "settings", component: SettingsView, meta: { title: "Settings" } },
  ],
});
