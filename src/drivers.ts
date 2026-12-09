import type { Driver } from "./types/valet";

/** A project's own driver: it is detected, never listed among the ones a site can be pinned to. */
const LOCAL_DRIVER = "LocalValetDriver";

/** Display name of a driver id: the catalog name, or the class name when the catalog lacks it. */
export function driverName(id: string | null, drivers: Driver[] | null): string | null {
  if (!id) return null;
  if (id === LOCAL_DRIVER) return "LocalValetDriver.php";

  return drivers?.find((driver) => driver.id === id)?.name ?? id.split("\\").pop() ?? id;
}
