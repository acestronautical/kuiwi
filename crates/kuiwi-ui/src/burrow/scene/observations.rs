//! A closer look at the room on show, not necessarily the last pose remembered.

use super::{Burrow, Clock, Room, Tally, above, does, here, in_library, is_night, swimming, whereabouts};

pub(crate) fn observation(burrow: &Burrow, tally: &Tally, clock: &Clock, room: Room, southern: bool) -> &'static str {
    if whereabouts(burrow, tally, clock) != room {
        let away = match room {
            Room::First => ["Kiwi is in the library.", "Try the library. Kiwi is among the books."],
            Room::Library => ["Kiwi is next door.", "Kiwi is back in the burrow."],
        };
        return away[super::mix(burrow.earned, 50) % away.len()];
    }
    let pose = match room {
        Room::Library => in_library(burrow, tally, clock),
        Room::First if swimming(burrow, here(burrow, tally)) => {
            let sea = if is_night(clock) {
                ["Kiwi is asleep in a sea of books.", "One more book and a bed of pages."]
            } else {
                ["Kiwi is swimming in books.", "One more book and the hoard has overflowed!"]
            };
            return sea[super::mix(burrow.earned, 50) % sea.len()];
        }
        Room::First => does(burrow, tally, clock, southern),
    };
    let lines: &[&str] = match pose {
        _ if burrow.is_carrying() => &[
            "Kiwi has a new book!", "A new book for the hoard.", "Kiwi has brought home a new book.",
            "One more book for Kiwi's collection.", "Kiwi can't wait to start his new book.", "A new book for the shelves.",
            "This new book might be his favourite.", "The hoard has grown by one book.",
        ],
        "k-sky" | "k-looks" => {
            let (sky, month) = above(clock, southern);
            match sky {
                "a-night" => match month {
                    12 | 1 | 2 => &["Kiwi is looking at the winter stars.", "The stars are bright in the cold sky."],
                    3..=5 => &["Kiwi is watching the spring stars.", "Kiwi is tracing a constellation."],
                    10 | 11 => &["Kiwi is watching the autumn sky.", "Kiwi is counting stars."],
                    _ => &["Kiwi is looking at the summer stars.", "Kiwi is tracing a constellation."],
                },
                "a-snow" => &["Kiwi is watching the snow fall.", "The snow is coming down very quietly."],
                "a-rain" => &["Kiwi is watching the rain.", "Kiwi is listening to the rain on the roof."],
                "a-autumn" => &["Kiwi is watching the leaves fall.", "Kiwi is looking up through the autumn leaves."],
                _ => observations(pose),
            }
        }
        "k-sweeps-table" if super::wilted(burrow) => &["Kiwi is sweeping up the last petals.", "Time to clear away the wilted flowers."],
        "k-sweeps" | "k-sweeps-table" if burrow.corn => &["Kiwi is sweeping up popcorn.", "There's still popcorn in the corners."],
        "k-dines" => match burrow.ate.last().map(String::as_str) {
            Some("pancakes") => &["Kiwi is having pancakes.", "A whole stack of pancakes for one."],
            Some("porridge") => &["Kiwi is having porridge.", "The porridge is just right."],
            Some("toast") | None => &["Kiwi is having toast.", "A little toast before the next chapter."],
            Some("spaghetti") => &["Kiwi is having spaghetti.", "One very long strand of spaghetti."],
            Some("dumplings") => &["Kiwi is having dumplings.", "Kiwi is letting his dumplings cool."],
            Some("pizza") => &["Kiwi is having pizza.", "Kiwi always saves the crust for last."],
            Some("croissant") => &["A croissant for breakfast.", "Flaky pastry and a lot of crumbs."],
            Some("berries") => &["Kiwi is having berries.", "Kiwi is saving the ripest berry for last."],
            Some("kiwi") => &["Kiwi is having kiwifruit.", "A snack with a familiar name."],
            Some("sandwich") => &["Kiwi is having a sandwich.", "Two slices and everything in between."],
            Some("sushi") => &["Kiwi is having sushi.", "A little rice on the end of his beak."],
            Some("tacos") => &["It's taco time.", "Kiwi is trying to keep the filling in."],
            Some("burger") => &["Kiwi is having a burger.", "A very tall order for one beak."],
            Some("potato") => &["A hot potato for Kiwi.", "Kiwi is waiting for his potato to cool."],
            Some("corn") => &["Kiwi is having corn.", "One kernel at a time."],
            Some("melon") => &["A slice of melon for Kiwi.", "Kiwi is picking out the melon seeds."],
            Some("worms") => &["Worms for supper.", "A favourite meal, still wriggling."],
            Some("pie") => &["Kiwi is having pie.", "A slice of pie between chapters."],
            Some("cheese") => &["Kiwi is having cheese.", "A little cheese before bed."],
            Some("doughnut") => &["A doughnut for Kiwi.", "Kiwi is eating his way around the hole."],
            _ => observations(pose),
        },
        _ => observations(pose),
    };
    let take = if burrow.is_carrying() { tally.finished } else { burrow.variant(pose) };
    lines[take % lines.len()]
}

fn observations(pose: &str) -> &'static [&'static str] {
    match pose {
        "k-listens" => &["Kiwi is listening to the rain.", "Rain is pattering on the roof."],
        "k-idles" => &["Kiwi is counting toes.", "Kiwi appears to be doing absolutely nothing.", "Kiwi is studying the ceiling."],
        "k-looks" | "k-behind" | "k-sky" => &["Kiwi is having a very long think.", "Something has caught Kiwi's eye.", "Kiwi is looking up."],
        "k-reads" | "k-reads2" | "k-reads3" | "k-chairreads" | "k-reads-belly" | "l-reads" => {
            &["Kiwi is deep in a book.", "Just one more chapter.", "Kiwi is reading a favourite passage again.",
              "Kiwi has lost track of time.", "That page deserved a second read.", "Kiwi is nearly at the good bit.",
              "Not a sound but the turn of a page.", "Kiwi has forgotten all about lunch.", "A story worth staying in for."]
        }
        "l-turns" => &["Kiwi is turning the page.", "A delicate job for the tip of a beak."],
        "l-bookmark" => &["Kiwi is marking the page.", "This looks like a good place to stop."],
        "k-nest-reads" => &["Kiwi is reading in his nest.", "A warm blanket and another chapter.", "Kiwi has made a little reading nook."],
        "k-grass-reads" => &["Kiwi has taken his book out into the grass.", "A blade of grass is keeping his place.", "The breeze keeps trying to turn the page."],
        "k-brush-reads" => &["Kiwi is brushing his beak between paragraphs.", "The toothbrush has stopped moving again."],
        "k-nest-coffee" => &["Kiwi is having coffee in bed.", "Kiwi has taken his coffee back to the nest."],
        "k-dozes" | "k-back" => &["Kiwi has fallen asleep reading.", "Kiwi didn't quite finish the chapter."],
        "l-naps" | "l-dozes" | "k-nest-dozes" => &["Kiwi has fallen asleep halfway through a chapter.", "The book has become a pillow."],
        "l-packs" => &["Kiwi is packing up books to give away.", "A few good books are off to new homes."],
        "l-dusts" => &["Kiwi is dusting the books.", "A little less dust on the classics."],
        "l-ladder" | "k-shelves" => &["Kiwi is sorting out the shelves.", "There's room for one more."],
        "k-balances" => &["Kiwi is balancing a stack of books.", "Steady now. One step at a time."],
        "k-carries-head" => &["Kiwi has a book on his head.", "A very well-balanced edition."],
        "k-carries-push" | "k-carries-moon" => &["Kiwi is pushing a book across the floor.", "This one has to go by land."],
        name if name.starts_with("k-carries") => &["Another book for the library.", "Kiwi is making room on the shelves."],
        "k-sleeps-standing" => &["Kiwi has fallen asleep standing up.", "Even his toes are asleep."],
        "k-sleeps-ball" => &["Kiwi has curled up into a little ball.", "A ball of feathers, gently snoring."],
        "k-sleepwalks" => &["Kiwi is walking in his sleep.", "His feet are awake, at least."],
        "k-pile" => &["Kiwi is asleep on a stack of books.", "A tall stack makes a fine bed."],
        "k-nest" => &["Kiwi is tucked up in his nest.", "Just a beak above the blankets."],
        "k-sleeps-back" => &["Four walls, two feet in the air.", "Kiwi is dreaming belly up."],
        "k-sleeps-cap" => &["Kiwi has put on his nightcap.", "A warm head makes for sweet dreams."],
        "k-sleeps-melts" => &["Kiwi is slowly sliding out of the chair.", "One sleepy beak is nearly on the floor."],
        "k-sleeps-pillow" => &["Kiwi has found the cool side of the pillow.", "A soft place to rest his beak."],
        "k-nest-snail" => &["The snail has found a warm place to rest.", "Kiwi is asleep with a snail on his back."],
        name if name.starts_with("k-sleeps") => &["Kiwi is fast asleep.", "Just the sound of a little snoring.", "Kiwi is sound asleep."],
        name if name.starts_with("k-unpacks") => &["Kiwi is opening a parcel.", "The wrapping is coming off."],
        "k-mends" => &["Kiwi is mending an old blanket.", "A patch should give it another winter."],
        "k-knits" => &["Kiwi is knitting a rug.", "Another row of stitches."],
        "k-folds" => &["Kiwi is folding a paper crane.", "A few more folds and it will be a bird."],
        "k-bow" => &["Some of the wrapping has stuck to Kiwi.", "The bow looks better on Kiwi."],
        "k-box" => &["Kiwi has found a use for the box.", "The box was the best part.", "Special delivery: one small bird."],
        "k-sailor" => &["Kiwi has made a paper hat.", "Captain Kiwi is ready to set sail."],
        "k-castle" => &["Kiwi has built a cardboard castle.", "His Majesty surveys the burrow."],
        "k-bubbles" => &["Kiwi is blowing bubbles.", "How big can a bubble get?"],
        "k-digs" => &["Kiwi is digging a tunnel.", "A little more room for books."],
        "k-tunnel" => &["Kiwi is peering into the tunnel.", "Kiwi is listening for an echo."],
        "k-waters" => &["Kiwi is watering the fern.", "A drink for the fern."],
        "k-flowers" => &["Kiwi has brought home flowers.", "A little bunch for the table.", "Kiwi picked these on the way home."],
        "k-plants" => &["Kiwi is planting a tree.", "A little shade for future reading."],
        "k-straightens" => &["Kiwi is straightening a picture.", "A fraction to the left. No, right."],
        "k-sweeps" | "k-sweeps-table" => &["Kiwi is sweeping up paper scraps.", "Kiwi is gathering up loose feathers.", "Kiwi is sweeping the dust out of the corners."],
        "k-trash" => &["Kiwi is taking out the rubbish.", "Out go the scraps."],
        "k-paints" => &["Kiwi is painting.", "Another picture for the wall."],
        "k-wash-rug" | "k-wash-old" => &["Kiwi is washing his rug.", "The rug is getting a good soak."],
        "k-dry-rug" | "k-dry-old" => &["Kiwi is hanging the rug out to dry.", "A good breeze for drying the rug."],
        "k-roll" => &["Kiwi is rolling in money.", "Counting coins the fun way."],
        "k-helmet" => &["Kiwi is trying the jar on for size.", "A little echoey in here."],
        "k-pay" => &["Kiwi is slipping the coins into an envelope.", "Exact change, down to the last coin."],
        "k-shop" => &["Kiwi is off to the shops.", "Kiwi has taken his savings to town."],
        "k-order" => &["Kiwi is filling out an order form.", "One last line for the delivery address."],
        "k-post" => &["Kiwi is taking an order to the postbox.", "Off to post a very important envelope."],
        "k-receipt" => &["Kiwi is checking the receipt.", "The numbers seem to add up."],
        "k-letter" => &["Kiwi is reading a letter.", "News from a friend.", "The postscript is the best bit."],
        "k-mail" => &["Kiwi is checking the mail.", "Perhaps the post has come.", "A quick peek in the mailbox."],
        "k-types" => &["Kiwi is typing.", "One key at a time."],
        "k-music" => &["Kiwi is playing the xylophone.", "A tune picked out by beak."],
        "k-records" => &["Kiwi is listening to a record.", "One more spin of a favourite record."],
        "k-dances-broom" => &["Kiwi is dancing with the broom.", "The broom knows all the steps.", "Sweeping can wait until the song ends."],
        "k-dances-leap" => &["Both feet off the ground!", "Kiwi knows exactly when the chorus starts."],
        "k-dances" => &["Kiwi is dancing.", "A little fancy footwork.", "They're playing his song on the radio."],
        "k-yoga" | "k-yoga-head" => &["Kiwi is practising yoga.", "That takes some balancing."],
        "k-lifts" => &["Kiwi is lifting weights.", "Training for the heavier books."],
        "k-standson" => &["The view is better from the stump.", "Kiwi feels a little taller today."],
        "k-perches" => &["Kiwi is perched on the bookcase.", "A bird's-eye view of the burrow."],
        "k-upside" => &["Kiwi is looking at things upside down.", "The ceiling makes a funny sort of floor."],
        "k-hero" => &["The blanket makes a fine cape.", "A very small hero stands tall."],
        "k-tent" => &["Kiwi has made a tent.", "A secret reading spot under the blanket."],
        "k-bath" => &["Kiwi is having a bath.", "Bubbles up to his beak."],
        "k-brushes" => &["Kiwi is brushing his beak.", "A good scrub, right to the tip."],
        "k-scratches" => &["Kiwi has an itch.", "There's the spot."],
        "k-coffee" | "k-coffee-sits" | "k-stumpcoffee" | "k-morning" | "k-dreams" => &["Kiwi is taking a coffee break.", "The coffee is still warm.", "A quiet moment with a mug.", "Kiwi likes his coffee strong."],
        "k-tea" | "k-tea-table" => &["Kiwi is having tea with a friend.", "Time for another cup.", "Tea for two."],
        "k-eats" | "k-eats-table" | "k-takeout" => &["Kiwi is having takeout.", "Dinner has arrived.", "Something delicious in a little carton."],
        "k-dines" => &["Kiwi has sat down to eat.", "Something good on the table.", "A bite between chapters."],
        "k-slurps" => &["Kiwi is slurping noodles.", "That noodle just keeps going."],
        "k-slurps-worms" => &["Kiwi is slurping up worms.", "A bowl of wriggly delicacies."],
        "k-slurps-salad" => &["Kiwi is having a salad.", "Something fresh and crunchy."],
        "k-cake" => &["Kiwi is having cake.", "A generous slice for a little bird."],
        "k-ice" => &["Kiwi is having ice cream.", "Better hurry before it melts."],
        "k-popcorn" => &["Kiwi is catching popcorn.", "Some of the popcorn has got away."],
        "k-puzzle" => &["Kiwi is working on a puzzle.", "That piece must fit somewhere."],
        "k-boardgame" => &["Kiwi is playing a board game.", "The hedgehog is a worthy opponent."],
        "k-worm" => &["Kiwi has spotted a worm.", "A tug of war in the grass."],
        "k-snail" => &["Kiwi has noticed a snail.", "A visitor with a house of its own."],
        "k-snail-out" => &["Kiwi is taking the snail outside.", "An express ride to the mailbox."],
        "k-spider" => &["Kiwi is taking the spider outside.", "A new address for a little web."],
        "k-chases" => &["Kiwi is chasing a butterfly.", "The butterfly is winning."],
        "k-leaves" => &["Kiwi has dived into the leaves.", "Two feet sticking out of autumn."],
        "k-kite" => &["Kiwi is flying a kite.", "Just enough wind for a flight."],
        "k-umbrella" => &["Kiwi is out in the rain.", "A dry beak and very wet feet."],
        "k-telescope" => &["Kiwi is looking through the telescope.", "A closer look at the stars."],
        "k-snowkiwi" => &["Kiwi has made a kiwi out of snow.", "An uncanny resemblance, if a little chilly."],
        "k-lantern" => &["Kiwi has a lantern.", "A little light for the new moon."],
        "k-birthday" => &["Another year in the burrow.", "Kiwi is making a wish."],
        "k-newyear" => &["Kiwi is ringing in the new year.", "A new year of books ahead!"],
        "k-fire" => &["Kiwi is sitting by the fire.", "Warm toes by the fire."],
        "k-eggs" => &["Kiwi is painting eggs.", "Each egg gets its own pattern."],
        "k-ghost" => &["A very familiar beak is poking out of that sheet.", "A small ghost with suspiciously familiar feet."],
        _ => unreachable!("missing observation for {pose}"),
    }
}

#[test]
fn every_kiwi_drawing_has_an_observation() {
    for part in &super::parts::PARTS {
        if part.name.starts_with("k-") || part.name.starts_with("l-") {
            assert!(observations(part.name).len() >= 2, "{}", part.name);
        }
    }
}
