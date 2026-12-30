# Neutral sample mail for store pictures: no real people, companies or the original developer.
# usage: neutral.sh <folder>...   (scratch copies only)
set -e
grep -rlE "Luan|luan|Gjokaj|gjokaj|iangle\.com|Riangle|northwind|Northwind|Stripe|stripe\.|Linear|linear\.|Notion|notion\.|Figma|figma\.|Google Calendar|google\.example|Lumen|Kovač" "$@" --include='*.rs' --include='*.kt' --include='*.swift' | while read -r f; do
perl -CSD -Mutf8 -i -pe '
 s/Luan Gjokaj/Nora Ellis/g; s/Gjokaj/Ellis/g; s/gjokaj\.dev/ellis.example/g;
 s/\bLuan\b/Nora/g; s/\bluan@/nora\@/g; s/"luan"/"nora"/g;
 s/(?<!com\.)\briangle\.com/harborline.example/g; s/"Riangle"/"Harborline"/g;
 s/northwind\.studio/harborline.example/g; s/Northwind/Harborline/g; s/northwind/harborline/g;
 s/"Stripe"/"Payments"/g; s/payouts\@stripe\.(com|example)/payouts\@payments.example/g;
 s/"Linear"/"Task Board"/g; s/view it in Linear/view it in Task Board/g; s/linear\.(app|example)/taskboard.example/g;
 s/"Notion"/"Team Notes"/g; s/mail\.notion\.so/teamnotes.example/g;
 s/"Figma"/"Design Board"/g; s/figma\.example/designboard.example/g;
 s/"Google Calendar"/"Team Calendar"/g; s/calendar\@google\.example/calendar\@teamcalendar.example/g;
' "$f"; echo "$f"; done
grep -rlE "Mirador moodboard|TAP Air|flytap|Airbnb|airbnb|NIM-2|aurora" "$@" --include='*.rs' --include='*.kt' --include='*.swift' | while read -r f; do
perl -CSD -Mutf8 -i -pe 's/Mirador moodboard/Studio moodboard/g; s/TAP Air Portugal/Flight Desk/g; s/flytap\.com/flightdesk.example/g; s/"Airbnb"/"Stay Desk"/g; s/airbnb\.com/staydesk.example/g; s/\bNIM-/APP-/g; s/for the aurora wallpaper/for the lobby wall/g; s/for the aurora/for the lobby wall/g' "$f"; done
