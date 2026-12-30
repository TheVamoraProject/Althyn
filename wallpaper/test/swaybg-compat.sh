# swaybg-compatibility check: pixel colours on screen for each option. Run with a display already set.
W=$(mktemp -d); mkdir -p $W/sw; convert -size 200x100 xc:red -fill blue -draw "rectangle 100,0 199,99" $W/sw/two.png; cp $W/sw/two.png "$W/sw/has #space ?.png"; WP=${WP:-althyn-wp}; fail=0
shot(){ grim - 2>/dev/null || import -window root png:-; }
px(){ convert $W/sw/now.png -format "%[hex:p{$1,$2}]" info: | cut -c1-6; }
run(){ "$WP" "$@" >$W/sw/last.log 2>&1 & P=$!; sleep 4; shot > $W/sw/now.png; }
is(){ got=$(px $2 $3); if [ "$got" = "$4" ]; then echo "ok   $1 ($got)"; else echo "FAIL $1: got $got want $4"; fail=1; fi; }
run -i $W/sw/two.png;                    is "default is stretch: left" 20 20 FF0000; is "default is stretch: right" 1260 780 0000FF; A=$P
run -i $W/sw/two.png -m fit -c 00ff00;   is "fit: bar uses -c" 640 10 00FF00; is "fit: image" 300 400 FF0000
kill -0 $A 2>/dev/null && { echo "FAIL old process still alive"; fail=1; } || echo "ok   new one replaces the old"
run -i $W/sw/two.png -m center -c '#00ff00'; is "center: outside" 100 100 00FF00; is "center: inside" 590 400 FF0000
run -i $W/sw/two.png -m tile;            is "tile from top-left" 20 20 FF0000; is "tile repeats" 220 120 FF0000; is "tile second half" 350 20 0000FF
run -i $W/sw/two.png -m fill;            is "fill" 20 400 FF0000
run -c 112233;                           is "-c alone is solid colour" 640 400 112233
run -i "$W/sw/has #space ?.png";         is "odd characters in path" 20 20 FF0000
run -o nosuchoutput -i $W/sw/two.png -o '*' -c 445566; is "-o: unmatched output falls back to *" 640 400 445566
kill $P; sleep 1; kill -0 $P 2>/dev/null && echo "FAIL kill \$! did not stop it" || echo "ok   kill \$! stops it"
echo "exit=$fail"
