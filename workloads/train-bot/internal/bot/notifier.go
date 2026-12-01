package bot

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"github.com/exampleowner/ops/workloads/train-bot/internal/domain"
	"github.com/exampleowner/ops/workloads/train-bot/internal/i18n"
	"github.com/exampleowner/ops/workloads/train-bot/internal/spacetime"
	"log"
	"sort"
	"strconv"
	"strings"
	"time"
)

type notificationRide struct {
	TrainID     string    `json:"train_id"`
	FromStation string    `json:"from_station"`
	ToStation   string    `json:"to_station"`
	DepartureAt time.Time `json:"departure_at"`
	ArrivalAt   time.Time `json:"arrival_at"`
	Signal      string    `json:"signal"`
	ReportedAt  time.Time `json:"reported_at"`
}
type notificationSighting struct {
	StationID   string           `json:"station_id"`
	StationName string           `json:"station_name"`
	Destination string           `json:"destination"`
	Train       notificationRide `json:"train"`
}
type notificationRecipient struct {
	User         int64                `json:"user"`
	Audience     string               `json:"audience"`
	Train        domain.TrainInstance `json:"train"`
	FavoriteFrom string               `json:"favorite_from"`
	FavoriteTo   string               `json:"favorite_to"`
	Route        string               `json:"route"`
	FavoriteIDs  [2]string            `json:"favorite_ids"`
}
type notificationTrain struct {
	domain.TrainInstance
	Stops []notificationStop `json:"stops"`
}
type notificationStop struct {
	ID string     `json:"id"`
	At *time.Time `json:"at"`
}
type notificationWatch struct {
	Train   string    `json:"train"`
	Started string    `json:"started"`
	Until   time.Time `json:"until"`
}
type notificationRoute struct {
	ID       string    `json:"id"`
	Name     string    `json:"name"`
	Stations []string  `json:"stations"`
	Started  string    `json:"started"`
	Until    time.Time `json:"until"`
}
type notificationFavorite struct {
	From     string `json:"from"`
	To       string `json:"to"`
	FromName string `json:"fromName"`
	ToName   string `json:"toName"`
}
type notificationMute struct {
	Train string    `json:"train"`
	Until time.Time `json:"until"`
}
type notificationPerson struct {
	User      string                 `json:"user"`
	Language  string                 `json:"language"`
	Style     string                 `json:"style"`
	Ride      *notificationWatch     `json:"ride"`
	Route     *notificationRoute     `json:"route"`
	Favorites []notificationFavorite `json:"favorites"`
	Mutes     []notificationMute     `json:"mutes"`
}
type notificationSnapshot struct {
	Version       uint32               `json:"version"`
	Kind          string               `json:"kind"`
	TrainID       string               `json:"trainId"`
	StationID     string               `json:"stationId"`
	StationName   string               `json:"stationName"`
	Destination   string               `json:"destination"`
	DestinationID string               `json:"destinationId"`
	Signal        string               `json:"signal"`
	ReportedAt    time.Time            `json:"reportedAt"`
	DumpChatID    string               `json:"dumpChatId"`
	Trains        []notificationTrain  `json:"trains"`
	People        []notificationPerson `json:"people"`
}
type notificationMessage struct {
	Ride      notificationRide      `json:"ride"`
	Sighting  *notificationSighting `json:"sighting"`
	Recipient notificationRecipient `json:"recipient"`
	Language  string                `json:"language"`
	Style     string                `json:"style"`
	History   string                `json:"history"`
}
type notificationPlan struct {
	RecipientID    string              `json:"recipientId"`
	WatchKind      string              `json:"watchKind"`
	WatchID        string              `json:"watchId"`
	WatchStartedAt string              `json:"watchStartedAt"`
	WatchUntil     string              `json:"watchUntil"`
	MuteTrainID    string              `json:"muteTrainId"`
	Payload        notificationMessage `json:"payload"`
}
type notificationEvent struct {
	ID           string `json:"id"`
	SnapshotJSON string `json:"snapshotJson"`
}
type notificationDelivery struct {
	ID          string `json:"id"`
	RecipientID string `json:"recipientId"`
	PayloadJSON string `json:"payloadJson"`
	ExpiresAt   string `json:"expiresAt"`
	LeaseToken  string `json:"leaseToken"`
}

type Notifier struct {
	client   *Client
	db       *spacetime.Syncer
	catalog  *i18n.Catalog
	loc      *time.Location
	web      string
	dumpChat int64
	wake     chan struct{}
}

func NewNotifier(client *Client, db *spacetime.Syncer, catalog *i18n.Catalog, loc *time.Location, web string, dumpChat int64) *Notifier {
	return &Notifier{client: client, db: db, catalog: catalog, loc: loc, web: strings.TrimRight(strings.TrimSpace(web), "/"), dumpChat: dumpChat, wake: make(chan struct{}, 1)}
}
func (n *Notifier) Wake() {
	select {
	case n.wake <- struct{}{}:
	default:
	}
}
func (n *Notifier) Configure(ctx context.Context) error {
	chat := ""
	if n.dumpChat != 0 {
		chat = strconv.FormatInt(n.dumpChat, 10)
	}
	_, err := n.db.CallReducer(ctx, "service_configure_notifications", []any{chat})
	return err
}
func (n *Notifier) t(lang, key string, args ...any) string {
	return n.catalog.T(domain.Language(lang), key, args...)
}
func (n *Notifier) clock(at time.Time) string { return at.In(n.loc).Format("15:04") }
func (n *Notifier) dumpClock(at time.Time) string {
	if at.IsZero() {
		return "unknown"
	}
	return n.clock(at)
}
func (n *Notifier) stamp(at time.Time) string {
	if at.IsZero() {
		return "unknown"
	}
	return at.In(n.loc).Format("2006-01-02 15:04:05")
}
func (n *Notifier) ago(lang string, now, at time.Time) string {
	minutes := int64(now.Sub(at) / time.Minute)
	if minutes <= 0 {
		return n.t(lang, "relative_now")
	}
	if minutes == 1 {
		return n.t(lang, "relative_one_min")
	}
	return n.t(lang, "relative_many_mins", minutes)
}
func (n *Notifier) signal(lang, signal string) string {
	key := "event_unknown"
	switch signal {
	case "INSPECTION_STARTED":
		key = "event_inspection_started"
	case "INSPECTION_IN_MY_CAR":
		key = "event_inspection_in_car"
	case "INSPECTION_ENDED":
		key = "event_inspection_ended"
	}
	return n.t(lang, key)
}
func (n *Notifier) alertKeyboard(lang, train string) any {
	rows := [][]map[string]any{{InlineButtonAny(n.t(lang, "btn_view_status"), BuildCallback("status", "view", train))}, {InlineButtonAny(n.t(lang, "btn_mute_30m"), BuildCallback("ride", "mute", "30", train))}}
	if n.web != "" {
		rows = append(rows, []map[string]any{WebAppInlineButton(n.t(lang, "btn_open_app"), n.web+"/app")})
	}
	return InlineKeyboardAny(rows...)
}
func (n *Notifier) appKeyboard(lang string) any {
	if n.web == "" {
		return nil
	}
	return InlineKeyboardAny([]map[string]any{WebAppInlineButton(n.t(lang, "btn_open_app"), n.web+"/app")})
}
func (n *Notifier) rideText(lang string, p notificationRide, r notificationRecipient, now time.Time) string {
	args := []any{n.signal(lang, p.Signal), p.FromStation, p.ToStation, n.clock(p.DepartureAt)}
	key := "alert_detailed"
	switch r.Audience {
	case "Corridor":
		args = append(args, r.Train.FromStation, r.Train.ToStation, n.clock(r.Train.DepartureAt))
		key = "alert_same_corridor"
	case "Saved":
		args = append(args, r.FavoriteFrom, r.FavoriteTo)
		key = "alert_saved_route"
	case "Route":
		args = append(args, r.Route)
		key = "alert_route_checkin"
	}
	args = append(args, n.ago(lang, now, p.ReportedAt))
	return n.t(lang, key, args...)
}
func (n *Notifier) sightingText(lang string, p notificationSighting, r notificationRecipient, now time.Time) string {
	args := []any{p.StationName, p.Train.FromStation, p.Train.ToStation, n.clock(p.Train.DepartureAt)}
	key := "station_sighting_alert_exact"
	switch r.Audience {
	case "Corridor":
		args = append(args, r.Train.FromStation, r.Train.ToStation, n.clock(r.Train.DepartureAt))
		key = "station_sighting_alert_same_corridor"
	case "Saved":
		args = append(args, r.FavoriteFrom, r.FavoriteTo)
		key = "station_sighting_alert_saved_route"
	case "Route":
		if p.Train.TrainID == "" {
			args = []any{p.StationName, r.Route}
			key = "station_sighting_alert_route_checkin_station"
		} else {
			args = append(args, r.Route)
			key = "station_sighting_alert_route_checkin"
		}
	case "Nearby":
		args = []any{p.StationName, r.Train.FromStation, r.Train.ToStation, n.clock(r.Train.DepartureAt)}
		key = "station_sighting_alert_nearby"
	}
	args = append(args, n.ago(lang, now, p.Train.ReportedAt))
	return n.t(lang, key, args...)
}
func stopSet(stops []notificationStop) map[string]bool {
	result := make(map[string]bool, len(stops))
	for _, stop := range stops {
		result[stop.ID] = true
	}
	return result
}
func notificationOverlap(a, b map[string]bool) float64 {
	if len(a) == 0 || len(b) == 0 {
		return 0
	}
	matched := 0
	for k := range a {
		if b[k] {
			matched++
		}
	}
	return float64(matched) / float64(min(len(a), len(b)))
}
func notificationFallback(name, id string) string {
	if strings.TrimSpace(name) == "" {
		return id
	}
	return name
}
func notificationDump(value string) string {
	if strings.TrimSpace(value) == "" {
		return "unknown"
	}
	return strings.TrimSpace(value)
}
func (n *Notifier) plan(snapshot notificationSnapshot) ([]notificationPlan, error) {
	if snapshot.Version != 1 || snapshot.Kind != "report" && snapshot.Kind != "station_sighting" {
		return nil, errors.New("unsupported notification snapshot")
	}
	sighting := snapshot.Kind == "station_sighting"
	var source *notificationTrain
	for i := range snapshot.Trains {
		if snapshot.Trains[i].ID == snapshot.TrainID {
			source = &snapshot.Trains[i]
			break
		}
	}
	stops := map[string]bool{}
	train := domain.TrainInstance{}
	if source != nil {
		stops = stopSet(source.Stops)
		train = source.TrainInstance
	}
	type corridor struct {
		train domain.TrainInstance
		stops map[string]bool
	}
	corridors := []corridor{}
	for _, candidate := range snapshot.Trains {
		set := stopSet(candidate.Stops)
		if notificationOverlap(stops, set) >= .8 && (!sighting || snapshot.StationID == "" || set[snapshot.StationID]) {
			corridors = append(corridors, corridor{candidate.TrainInstance, set})
		}
	}
	ride := notificationRide{TrainID: snapshot.TrainID, FromStation: train.FromStation, ToStation: train.ToStation, DepartureAt: train.DepartureAt, ArrivalAt: train.ArrivalAt, Signal: snapshot.Signal, ReportedAt: snapshot.ReportedAt}
	var platform *notificationSighting
	if sighting {
		platform = &notificationSighting{StationID: snapshot.StationID, StationName: notificationFallback(snapshot.StationName, snapshot.StationID), Destination: notificationFallback(snapshot.Destination, train.ToStation), Train: ride}
	}
	type priority struct {
		value     int
		recipient notificationRecipient
	}
	recipients := map[int64]priority{}
	add := func(value int, r notificationRecipient) {
		if previous, ok := recipients[r.User]; ok && previous.value <= value {
			return
		}
		recipients[r.User] = priority{value, r}
	}
	for _, person := range snapshot.People {
		user, err := strconv.ParseInt(person.User, 10, 64)
		if err != nil {
			return nil, err
		}
		if user <= 0 {
			return nil, errors.New("invalid notification recipient")
		}
		if watch := person.Ride; watch != nil {
			if watch.Train == snapshot.TrainID && (!sighting || source != nil) {
				t := train
				t.ID = snapshot.TrainID
				add(0, notificationRecipient{User: user, Audience: "Exact", Train: t})
			}
			for _, item := range corridors {
				if item.train.ID != snapshot.TrainID && watch.Train == item.train.ID {
					add(2, notificationRecipient{User: user, Audience: "Corridor", Train: item.train})
				}
			}
			if sighting && snapshot.TrainID == "" {
				for _, item := range snapshot.Trains {
					if watch.Train != item.ID {
						continue
					}
					for _, stop := range item.Stops {
						if stop.ID == snapshot.StationID && stop.At != nil && !stop.At.Before(snapshot.ReportedAt.Add(-30*time.Minute)) && !stop.At.After(snapshot.ReportedAt.Add(30*time.Minute)) {
							add(0, notificationRecipient{User: user, Audience: "Nearby", Train: item.TrainInstance})
							break
						}
					}
				}
			}
		}
		for _, favorite := range person.Favorites {
			if favorite.From == "" || favorite.To == "" {
				continue
			}
			for _, item := range corridors {
				if item.stops[favorite.From] && item.stops[favorite.To] {
					add(4, notificationRecipient{User: user, Audience: "Saved", FavoriteFrom: notificationFallback(favorite.FromName, favorite.From), FavoriteTo: notificationFallback(favorite.ToName, favorite.To), FavoriteIDs: [2]string{favorite.From, favorite.To}})
					break
				}
			}
		}
		if route := person.Route; route != nil {
			set := map[string]bool{}
			for _, id := range route.Stations {
				set[id] = true
			}
			if notificationOverlap(set, stops) >= .75 || sighting && set[snapshot.StationID] {
				add(3, notificationRecipient{User: user, Audience: "Route", Route: notificationFallback(route.Name, route.ID)})
			}
		}
	}
	ids := make([]int64, 0, len(recipients))
	for id := range recipients {
		ids = append(ids, id)
	}
	sort.Slice(ids, func(i, j int) bool { return ids[i] < ids[j] })
	planned := []notificationPlan{}
	for _, id := range ids {
		recipient := recipients[id].recipient
		var person *notificationPerson
		for i := range snapshot.People {
			if snapshot.People[i].User == strconv.FormatInt(id, 10) {
				person = &snapshot.People[i]
				break
			}
		}
		if person == nil {
			return nil, errors.New("notification recipient missing")
		}
		muteTrain := recipient.Train.ID
		if muteTrain == "" {
			muteTrain = snapshot.TrainID
		}
		muted := false
		for _, mute := range person.Mutes {
			if muteTrain != "" && mute.Train == muteTrain && !mute.Until.Before(snapshot.ReportedAt) {
				muted = true
				break
			}
		}
		if muted {
			continue
		}
		kind, watchID, started, until := "", "", "", ""
		switch recipient.Audience {
		case "Saved":
			kind = "favorite"
			raw, err := json.Marshal(recipient.FavoriteIDs)
			if err != nil {
				return nil, err
			}
			watchID = string(raw)
		case "Route":
			if person.Route == nil {
				return nil, errors.New("notification route missing")
			}
			kind = "route"
			watchID = person.Route.ID
			started = person.Route.Started
			until = person.Route.Until.UTC().Format(time.RFC3339Nano)
		default:
			if person.Ride == nil {
				return nil, errors.New("notification ride missing")
			}
			kind = "ride"
			watchID = person.Ride.Train
			started = person.Ride.Started
			until = person.Ride.Until.UTC().Format(time.RFC3339Nano)
		}
		planned = append(planned, notificationPlan{RecipientID: person.User, WatchKind: kind, WatchID: watchID, WatchStartedAt: started, WatchUntil: until, MuteTrainID: muteTrain, Payload: notificationMessage{Ride: ride, Sighting: platform, Recipient: recipient, Language: person.Language, Style: person.Style}})
	}
	if snapshot.DumpChatID != "" {
		text := ""
		if platform != nil {
			p := platform
			lines := []string{fmt.Sprintf("Perona novērojums | %s", n.stamp(p.Train.ReportedAt)), fmt.Sprintf("Stacija: %s (%s)", notificationDump(p.StationName), notificationDump(p.StationID))}
			if snapshot.DestinationID != "" || strings.TrimSpace(p.Destination) != "" {
				lines = append(lines, fmt.Sprintf("Galamērķis: %s (%s)", notificationDump(p.Destination), notificationDump(snapshot.DestinationID)))
			}
			if p.Train.TrainID != "" {
				lines = append(lines, fmt.Sprintf("Atbilstošais vilciena ID: %s", notificationDump(p.Train.TrainID)), fmt.Sprintf("Atbilstošais maršruts: %s -> %s", notificationDump(p.Train.FromStation), notificationDump(p.Train.ToStation)), fmt.Sprintf("Atbilstošie laiki: %s -> %s", n.dumpClock(p.Train.DepartureAt), n.dumpClock(p.Train.ArrivalAt)))
			}
			text = strings.Join(lines, "\n")
		} else {
			text = fmt.Sprintf("Pārbaudes ziņojums | %s\nVilciena ID: %s\nMaršruts: %s -> %s\nLaiki: %s -> %s\nSignāls: %s", n.stamp(ride.ReportedAt), notificationDump(ride.TrainID), notificationDump(ride.FromStation), notificationDump(ride.ToStation), n.dumpClock(ride.DepartureAt), n.dumpClock(ride.ArrivalAt), n.signal("LV", ride.Signal))
		}
		for _, history := range splitDump([]string{text}, 3500) {
			planned = append(planned, notificationPlan{RecipientID: snapshot.DumpChatID, WatchKind: "history", Payload: notificationMessage{Ride: ride, Recipient: notificationRecipient{Audience: "Exact"}, History: history}})
		}
	}
	return planned, nil
}
func splitDump(items []string, maxBytes int) []string {
	if maxBytes == 0 {
		maxBytes = 3500
	}
	chunks := []string{}
	current := ""
	for _, item := range items {
		remaining := strings.TrimSpace(item)
		for remaining != "" {
			cut := len(remaining)
			if cut > maxBytes {
				cut = maxBytes
				if at := strings.LastIndexByte(remaining[:maxBytes], '\n'); at >= maxBytes/2 {
					cut = at
				}
			}
			part := strings.TrimSpace(remaining[:cut])
			remaining = strings.TrimSpace(remaining[cut:])
			if part == "" {
				continue
			}
			if current == "" {
				current = part
			} else if len(current)+2+len(part) <= maxBytes {
				current += "\n\n" + part
			} else {
				chunks = append(chunks, current)
				current = part
			}
		}
	}
	if current != "" {
		chunks = append(chunks, current)
	}
	return chunks
}
func (n *Notifier) render(message notificationMessage, discreet bool, now time.Time) (string, any) {
	if message.History != "" {
		return message.History, nil
	}
	detail := !discreet && message.Style == "DETAILED"
	lang := message.Language
	if message.Sighting != nil {
		text := n.t(lang, "station_sighting_alert_discreet")
		if detail {
			text = n.sightingText(lang, *message.Sighting, message.Recipient, now)
		}
		if strings.TrimSpace(message.Recipient.Train.ID) == "" {
			return text, n.appKeyboard(lang)
		}
		return text, n.alertKeyboard(lang, message.Recipient.Train.ID)
	}
	text := n.t(lang, "alert_discreet")
	if detail {
		text = n.rideText(lang, message.Ride, message.Recipient, now)
	}
	if message.Recipient.Audience == "Exact" {
		return text, n.alertKeyboard(lang, message.Ride.TrainID)
	}
	return text, n.appKeyboard(lang)
}
func notificationField(payload any, key string, dest any) error {
	object, ok := payload.(map[string]any)
	if !ok {
		return nil
	}
	raw, err := json.Marshal(object[key])
	if err != nil {
		return err
	}
	return json.Unmarshal(raw, dest)
}
func (n *Notifier) Run(ctx context.Context) error {
	perChat := map[int64]time.Time{}
	for {
		if ctx.Err() != nil {
			return nil
		}
		delay, err := n.step(ctx, perChat)
		if err != nil {
			if ctx.Err() != nil {
				return nil
			}
			log.Printf("notification delivery: %v", err)
			delay = time.Second
		}
		timer := time.NewTimer(delay)
		select {
		case <-ctx.Done():
			timer.Stop()
			return nil
		case <-n.wake:
			timer.Stop()
		case <-timer.C:
		}
	}
}
func waitNotification(ctx context.Context, delay time.Duration) bool {
	timer := time.NewTimer(delay)
	defer timer.Stop()
	select {
	case <-ctx.Done():
		return false
	case <-timer.C:
		return true
	}
}
func (n *Notifier) step(ctx context.Context, perChat map[int64]time.Time) (time.Duration, error) {
	available, err := n.db.CallProcedure(ctx, "service_next_notification_event", []any{})
	if err != nil {
		return 0, err
	}
	var event *notificationEvent
	if err := notificationField(available, "event", &event); err != nil {
		return 0, err
	}
	if event == nil {
		object, _ := available.(map[string]any)
		next, _ := object["nextAttemptAt"].(string)
		if next == "" {
			return 30 * time.Second, nil
		}
		at, err := time.Parse(time.RFC3339Nano, next)
		if err != nil {
			return 0, err
		}
		delay := max(time.Duration(0), time.Until(at))
		if delay > 0 {
			return min(delay, 30*time.Second), nil
		}
	}
	if event != nil {
		var snapshot notificationSnapshot
		if err := json.Unmarshal([]byte(event.SnapshotJSON), &snapshot); err != nil {
			return 0, err
		}
		plan, err := n.plan(snapshot)
		if err != nil {
			return 0, err
		}
		raw, err := json.Marshal(plan)
		if err != nil {
			return 0, err
		}
		if _, err = n.db.CallReducer(ctx, "service_expand_notification_event", []any{event.ID, string(raw)}); err != nil {
			return 0, err
		}
	}
	claimed, err := n.db.CallProcedure(ctx, "service_claim_notification", []any{})
	if err != nil {
		return 0, err
	}
	var delivery *notificationDelivery
	if err := notificationField(claimed, "delivery", &delivery); err != nil {
		return 0, err
	}
	if delivery == nil {
		return time.Second, nil
	}
	chat, err := strconv.ParseInt(delivery.RecipientID, 10, 64)
	if err != nil {
		return 0, err
	}
	now := time.Now()
	for id, at := range perChat {
		if !at.After(now) {
			delete(perChat, id)
		}
	}
	ready := perChat[chat]
	if perChat[0].After(ready) {
		ready = perChat[0]
	}
	if delay := time.Until(ready); delay > 0 && !waitNotification(ctx, delay) {
		return 0, nil
	}
	checked, err := n.db.CallProcedure(ctx, "service_check_notification", []any{delivery.ID, delivery.LeaseToken})
	if err != nil {
		return 0, err
	}
	result, _ := checked.(map[string]any)
	if result["allowed"] != true {
		return 0, nil
	}
	now = time.Now()
	if delivery.ExpiresAt != "" {
		expiry, err := time.Parse(time.RFC3339Nano, delivery.ExpiresAt)
		if err != nil {
			return 0, err
		}
		if !expiry.After(now) {
			return 0, n.finish(ctx, *delivery, "retry", 0, "")
		}
	}
	var message notificationMessage
	if err := json.Unmarshal([]byte(delivery.PayloadJSON), &message); err != nil {
		return 0, err
	}
	text, markup := n.render(message, result["discreet"] == true, now)
	messageID, err := n.client.SendNotification(ctx, chat, text, markup)
	if ctx.Err() != nil {
		return 0, nil
	}
	perChat[chat] = time.Now().Add(time.Second)
	perChat[0] = time.Now().Add(200 * time.Millisecond)
	outcome, delay := "sent", uint32(0)
	if err != nil {
		outcome = "retry"
		var api *TelegramError
		if errors.As(err, &api) {
			delay = api.RetryAfterSeconds
			if api.Permanent {
				outcome = "permanent"
			}
		}
		messageID = ""
	}
	return 0, n.finish(ctx, *delivery, outcome, delay, messageID)
}
func (n *Notifier) finish(ctx context.Context, delivery notificationDelivery, outcome string, delay uint32, messageID string) error {
	// Retry the receipt, never the send, while its database acknowledgement is uncertain.
	for {
		_, err := n.db.CallReducer(ctx, "service_finish_notification", []any{delivery.ID, delivery.LeaseToken, outcome, delay, messageID})
		if err == nil || ctx.Err() != nil {
			return nil
		}
		log.Printf("notification receipt: %v", err)
		if !waitNotification(ctx, time.Second) {
			return nil
		}
	}
}
