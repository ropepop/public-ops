package web

import (
	"embed"
	"encoding/json"
	"html/template"
)

//go:embed static diagnostic pwa welcome error.html
var assets embed.FS

func newTemplates() (*template.Template, error) {
	earlyMedia, err := assets.ReadFile("static/early-media.js")
	if err != nil {
		return nil, err
	}
	t := template.New("ticket").Funcs(template.FuncMap{
		"earlyMediaScript": func() template.JS { return template.JS(earlyMedia) },
	})
	for _, name := range []string{"static/index.html.tmpl", "static/admin.html.tmpl", "diagnostic/hdr-diagnostic.html.tmpl", "welcome/index.html.tmpl"} {
		b, err := assets.ReadFile(name)
		if err != nil {
			return nil, err
		}
		if _, err = t.New(name).Parse(string(b)); err != nil {
			return nil, err
		}
	}
	return t, nil
}
func scriptJSON(value any) template.JS { raw, _ := json.Marshal(value); return template.JS(raw) }
