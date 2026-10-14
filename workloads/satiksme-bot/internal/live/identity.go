package live

import "satiksmebot/internal/model"

// The private analyzer uses the public helper's one stable identity owner.
func PublicVehicleID(vehicle model.LiveVehicle, index uint64) string {
	return livePublicID(cliVehicle{
		ID:             vehicle.ID,
		Mode:           vehicle.Mode,
		RouteLabel:     vehicle.RouteLabel,
		LiveRowID:      vehicle.LiveRowID,
		VehicleCode:    vehicle.VehicleCode,
		Direction:      vehicle.Direction,
		Destination:    vehicle.Destination,
		StopID:         vehicle.StopID,
		ArrivalSeconds: int64(vehicle.ArrivalSeconds),
	}, index)
}
