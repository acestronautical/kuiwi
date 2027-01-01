//! A closer look at the room on show, not necessarily the last pose remembered.

use super::{Burrow, Clock, Room, Tally, above, does, here, in_library, is_night, swimming, whereabouts};

pub(crate) fn observation(burrow: &Burrow, tally: &Tally, clock: &Clock, room: Room, southern: bool) -> &'static str {
    if whereabouts(burrow, tally, clock) != room {
        let away = match room {
            Room::First => ["He's in the library.", "Try the library. Look between the books."],
            Room::Library => ["He's next door.", "Back in the burrow, by the look of it."],
        };
        return away[super::mix(burrow.earned, 50) % away.len()];
    }
    let pose = match room {
        Room::Library => in_library(burrow, tally, clock),
        Room::First if swimming(burrow, here(burrow, tally)) => {
            let sea = if is_night(clock) {
                ["Fast asleep in a sea of books.", "One more book and a bed of pages."]
            } else {
                ["Swimming in books.", "One more book and the hoard has overflowed!"]
            };
            return sea[super::mix(burrow.earned, 50) % sea.len()];
        }
        Room::First => does(burrow, tally, clock, southern),
    };
    let lines: &[&str] = match pose {
        _ if burrow.is_carrying() => &[
            "A new book!", "A new book for the hoard.", "He's brought home a new book.",
            "One more book for the collection.", "He can't wait to start his new book.", "A new book for the shelves.",
            "This new book might be his favourite.", "The hoard has grown by one book.",
        ],
        "k-sky" | "k-looks" => {
            let (sky, month) = above(clock, southern);
            match sky {
                "a-night" => match month {
                    12 | 1 | 2 => &["He's looking at the winter stars.", "The stars are bright in the cold sky."],
                    3..=5 => &["He's watching the spring stars.", "He's tracing a constellation."],
                    10 | 11 => &["He's watching the autumn sky.", "He's counting stars."],
                    _ => &["He's looking at the summer stars.", "He's tracing a constellation."],
                },
                "a-snow" => &["He's watching the snow fall.", "The snow is coming down very quietly."],
                "a-rain" => &["He's watching the rain.", "He's listening to the rain on the roof."],
                "a-autumn" => &["He's watching the leaves fall.", "He's looking up through the autumn leaves."],
                _ => observations(pose),
            }
        }
        "k-sweeps-table" if super::wilted(burrow) => &["He's sweeping up the last petals.", "Time to clear away the wilted flowers."],
        "k-sweeps" | "k-sweeps-table" if burrow.corn => &["He's sweeping up popcorn.", "There's still popcorn in the corners."],
        "k-dines" => match burrow.ate.last().map(String::as_str) {
            Some("pancakes") => &["He's having pancakes.", "A whole stack of pancakes for one."],
            Some("porridge") => &["He's having porridge.", "The porridge is just right."],
            Some("toast") | None => &["He's having toast.", "A little toast before the next chapter."],
            Some("spaghetti") => &["He's having spaghetti.", "One very long strand of spaghetti."],
            Some("dumplings") => &["He's having dumplings.", "He's letting his dumplings cool."],
            Some("pizza") => &["He's having pizza.", "He always saves the crust for last."],
            Some("croissant") => &["A croissant for breakfast.", "Flaky pastry and a lot of crumbs."],
            Some("berries") => &["He's having berries.", "He's saving the ripest berry for last."],
            Some("kiwi") => &["A little kiwifruit.", "How many seeds can one fruit hold?"],
            Some("sandwich") => &["He's having a sandwich.", "Two slices and everything in between."],
            Some("sushi") => &["He's having sushi.", "A little rice on the end of his beak."],
            Some("tacos") => &["It's taco time.", "He's trying to keep the filling in."],
            Some("burger") => &["He's having a burger.", "A very tall order for one beak."],
            Some("potato") => &["Careful, that's hot!", "He's waiting for his potato to cool."],
            Some("corn") => &["He's having corn.", "One kernel at a time."],
            Some("melon") => &["A cool slice of melon.", "He's picking out the melon seeds."],
            Some("worms") => &["Worms for supper.", "A favourite meal, still wriggling."],
            Some("pie") => &["He's having pie.", "A slice of pie between chapters."],
            Some("cheese") => &["He's having cheese.", "A little cheese before bed."],
            Some("doughnut") => &["A doughnut all to himself.", "He's eating his way around the hole."],
            _ => observations(pose),
        },
        _ => observations(pose),
    };
    let take = if burrow.is_carrying() { tally.finished } else { burrow.variant(pose) };
    lines[take % lines.len()]
}

fn observations(pose: &str) -> &'static [&'static str] {
    match pose {
        "k-listens" => &["He's listening to the rain.", "Rain is pattering on the roof."],
        "k-idles" => &["He's counting toes.", "He appears to be doing absolutely nothing.", "He's studying the ceiling."],
        "k-looks" | "k-behind" | "k-sky" => &["A very long think.", "Something has caught his eye.", "He's looking up."],
        "k-reads" | "k-reads2" | "k-reads3" | "k-chairreads" | "k-reads-belly" | "l-reads" => {
            &["He's deep in a book.", "Just one more chapter.", "He's reading a favourite passage again.",
              "He's lost track of time.", "That page deserved a second read.", "He's nearly at the good bit.",
              "Not a sound but the turn of a page.", "He's forgotten all about lunch.", "A story worth staying in for."]
        }
        "l-turns" => &["He's turning the page.", "A delicate job for the tip of a beak."],
        "l-bookmark" => &["He's marking the page.", "This looks like a good place to stop."],
        "k-nest-reads" => &["He's reading in his nest.", "A warm blanket and another chapter.", "He's made a little reading nook."],
        "k-grass-reads" => &["He's taken his book out into the grass.", "A blade of grass is keeping his place.", "The breeze keeps trying to turn the page."],
        "k-brush-reads" => &["He's brushing his beak between paragraphs.", "The toothbrush has stopped moving again."],
        "k-nest-coffee" => &["He's having coffee in bed.", "He's taken his coffee back to the nest."],
        "k-dozes" | "k-back" => &["He's fallen asleep reading.", "He didn't quite finish the chapter."],
        "l-naps" | "l-dozes" | "k-nest-dozes" => &["He's fallen asleep halfway through a chapter.", "The book has become a pillow."],
        "l-packs" => &["He's packing up books to give away.", "A few good books are off to new homes."],
        "l-dusts" => &["He's dusting the books.", "A little less dust on the classics."],
        "l-ladder" | "k-shelves" => &["He's sorting out the shelves.", "There's room for one more."],
        "k-balances" => &["He's balancing a stack of books.", "Steady now. One step at a time."],
        "k-carries-head" => &["He has a book on his head.", "A very well-balanced edition."],
        "k-carries-push" | "k-carries-moon" => &["He's pushing a book across the floor.", "This one has to go by land."],
        name if name.starts_with("k-carries") => &["Another book for the library.", "He's making room on the shelves."],
        "k-sleeps-standing" => &["He's fallen asleep standing up.", "Even his toes are asleep."],
        "k-sleeps-ball" => &["He's curled up into a little ball.", "A ball of feathers, gently snoring."],
        "k-sleepwalks" => &["He's walking in his sleep.", "His feet are awake, at least."],
        "k-pile" => &["He's asleep on a stack of books.", "A tall stack makes a fine bed."],
        "k-nest" => &["He's tucked up in his nest.", "Just a beak above the blankets."],
        "k-sleeps-back" => &["Four walls, two feet in the air.", "He's dreaming belly up."],
        "k-sleeps-cap" => &["He's put on his nightcap.", "A warm head makes for sweet dreams."],
        "k-sleeps-melts" => &["He's slowly sliding out of the chair.", "One sleepy beak is nearly on the floor."],
        "k-sleeps-pillow" => &["He's found the cool side of the pillow.", "A soft place to rest his beak."],
        "k-nest-snail" => &["The snail has found a warm place to rest.", "He's asleep with a snail on his back."],
        name if name.starts_with("k-sleeps") => &["He's fast asleep.", "Just the sound of a little snoring.", "He's sound asleep."],
        name if name.starts_with("k-unpacks") => &["He's opening a parcel.", "The wrapping is coming off."],
        "k-mends" => &["He's mending an old blanket.", "A patch should give it another winter."],
        "k-knits" => &["He's knitting a rug.", "Another row of stitches."],
        "k-folds" => &["He's folding a paper crane.", "A few more folds and it will be a bird."],
        "k-bow" => &["Some of the wrapping has stuck to his feathers.", "The bow looks better on him."],
        "k-box" => &["He's found a use for the box.", "The box was the best part.", "Special delivery: one small bird."],
        "k-sailor" => &["He's made a paper hat.", "The captain is ready to set sail."],
        "k-castle" => &["He's built a cardboard castle.", "His Majesty surveys the burrow."],
        "k-bubbles" => &["He's blowing bubbles.", "How big can a bubble get?"],
        "k-digs" => &["He's digging a tunnel.", "A little more room for books."],
        "k-tunnel" => &["He's peering into the tunnel.", "He's listening for an echo."],
        "k-waters" => &["He's watering the fern.", "A drink for the fern."],
        "k-flowers" => &["He's brought home flowers.", "A little bunch for the table.", "He picked these on the way home."],
        "k-plants" => &["He's planting a tree.", "A little shade for future reading."],
        "k-straightens" => &["He's straightening a picture.", "A fraction to the left. No, right."],
        "k-sweeps" | "k-sweeps-table" => &["He's sweeping up paper scraps.", "He's gathering up loose feathers.", "He's sweeping the dust out of the corners."],
        "k-trash" => &["He's taking out the rubbish.", "Out go the scraps."],
        "k-paints" => &["He's painting.", "Another picture for the wall."],
        "k-wash-rug" | "k-wash-old" => &["He's washing his rug.", "The rug is getting a good soak."],
        "k-dry-rug" | "k-dry-old" => &["He's hanging the rug out to dry.", "A good breeze for drying the rug."],
        "k-roll" => &["He's rolling in money.", "Counting coins the fun way."],
        "k-helmet" => &["He's trying the jar on for size.", "A little echoey in here."],
        "k-pay" => &["He's slipping the coins into an envelope.", "Exact change, down to the last coin."],
        "k-shop" => &["He's off to the shops.", "He's taken his savings to town."],
        "k-order" => &["He's filling out an order form.", "One last line for the delivery address."],
        "k-post" => &["He's taking an order to the postbox.", "Off to post a very important envelope."],
        "k-receipt" => &["He's checking the receipt.", "The numbers seem to add up."],
        "k-letter" => &["He's reading a letter.", "News from a friend.", "The postscript is the best bit."],
        "k-mail" => &["He's checking the mail.", "Perhaps the post has come.", "A quick peek in the mailbox."],
        "k-types" => &["He's typing.", "One key at a time."],
        "k-music" => &["He's playing the xylophone.", "A tune picked out by beak."],
        "k-records" => &["He's listening to a record.", "One more spin of a favourite record."],
        "k-dances-broom" => &["He's dancing with the broom.", "The broom knows all the steps.", "Sweeping can wait until the song ends."],
        "k-dances-leap" => &["Both feet off the ground!", "He knows exactly when the chorus starts."],
        "k-dances" => &["He's dancing.", "A little fancy footwork.", "They're playing his song on the radio."],
        "k-yoga" | "k-yoga-head" => &["He's practising yoga.", "That takes some balancing."],
        "k-lifts" => &["He's lifting weights.", "Training for the heavier books."],
        "k-standson" => &["The view is better from the stump.", "He feels a little taller today."],
        "k-perches" => &["He's perched on the bookcase.", "A bird's-eye view of the burrow."],
        "k-upside" => &["He's looking at things upside down.", "The ceiling makes a funny sort of floor."],
        "k-hero" => &["The blanket makes a fine cape.", "A very small hero stands tall."],
        "k-tent" => &["He's made a tent.", "A secret reading spot under the blanket."],
        "k-bath" => &["He's having a bath.", "Bubbles up to his beak."],
        "k-brushes" => &["He's brushing his beak.", "A good scrub, right to the tip."],
        "k-scratches" => &["He has an itch.", "There's the spot."],
        "k-coffee" | "k-coffee-sits" | "k-stumpcoffee" | "k-morning" | "k-dreams" => &["He's taking a coffee break.", "The coffee is still warm.", "A quiet moment with a mug.", "He likes his coffee strong."],
        "k-tea" | "k-tea-table" => &["He's having tea with a friend.", "Time for another cup.", "Tea for two."],
        "k-eats" | "k-eats-table" | "k-takeout" => &["He's having takeout.", "Dinner has arrived.", "Something delicious in a little carton."],
        "k-dines" => &["He's sat down to eat.", "Something good on the table.", "A bite between chapters."],
        "k-slurps" => &["He's slurping noodles.", "That noodle just keeps going."],
        "k-slurps-worms" => &["He's slurping up worms.", "A bowl of wriggly delicacies."],
        "k-slurps-salad" => &["He's having a salad.", "Something fresh and crunchy."],
        "k-cake" => &["He's having cake.", "A generous slice for a little bird."],
        "k-ice" => &["He's having ice cream.", "Better hurry before it melts."],
        "k-popcorn" => &["He's catching popcorn.", "Some of the popcorn has got away."],
        "k-puzzle" => &["He's working on a puzzle.", "That piece must fit somewhere."],
        "k-boardgame" => &["He's playing a board game.", "The hedgehog is a worthy opponent."],
        "k-worm" => &["He's spotted a worm.", "A tug of war in the grass."],
        "k-snail" => &["He's noticed a snail.", "A visitor with a house of its own."],
        "k-snail-out" => &["He's taking the snail outside.", "An express ride to the mailbox."],
        "k-spider" => &["He's taking the spider outside.", "A new address for a little web."],
        "k-chases" => &["He's chasing a butterfly.", "The butterfly is winning."],
        "k-leaves" => &["He's dived into the leaves.", "Two feet sticking out of autumn."],
        "k-kite" => &["He's flying a kite.", "Just enough wind for a flight."],
        "k-umbrella" => &["He's out in the rain.", "A dry beak and very wet feet."],
        "k-telescope" => &["He's looking through the telescope.", "A closer look at the stars."],
        "k-snowkiwi" => &["A self-portrait in snow.", "An uncanny resemblance, if a little chilly."],
        "k-lantern" => &["He has a lantern.", "A little light for the new moon."],
        "k-birthday" => &["Another year in the burrow.", "He's making a wish."],
        "k-newyear" => &["He's ringing in the new year.", "A new year of books ahead!"],
        "k-fire" => &["He's sitting by the fire.", "Warm toes by the fire."],
        "k-eggs" => &["He's painting eggs.", "Each egg gets its own pattern."],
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
