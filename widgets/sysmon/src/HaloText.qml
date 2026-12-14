import QtQuick

// Text for a transparent widget: a soft outline in the theme's halo color
// keeps it readable over any wallpaper or window.
Text {
    color: theme.foreground
    font.family: "monospace"
    font.pixelSize: 11
    style: Text.Outline
    styleColor: theme.halo
    font.features: { "tnum": 1 }
}
