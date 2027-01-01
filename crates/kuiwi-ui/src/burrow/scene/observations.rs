//! A closer look at the room on show, not necessarily the last pose remembered.

use super::{Burrow, Clock, Room, Tally, above, does, here, in_library, is_night, mix, swimming, whereabouts};

pub(crate) fn observation(burrow: &Burrow, tally: &Tally, clock: &Clock, room: Room, southern: bool) -> &'static str {
    if whereabouts(burrow, tally, clock) != room {
        return match room {
            Room::First => "Kiwi is in the library.",
            Room::Library => "Kiwi is next door.",
        };
    }
    let pose = match room {
        Room::Library => in_library(burrow, tally, clock),
        Room::First if swimming(burrow, here(burrow, tally)) => {
            return if is_night(clock) { "Kiwi is asleep in a sea of books." } else { "Kiwi is swimming in books." };
        }
        Room::First => does(burrow, tally, clock, southern),
    };
    let lines = match pose {
        "k-sky" | "k-looks" | "k-telescope" => {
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
        "k-sweeps" | "k-sweeps-table" if burrow.corn => &["Kiwi is sweeping up popcorn.", "There's still popcorn in the corners."],
        "k-dines" => match burrow.ate.last().map(String::as_str) {
            Some("pancakes") => &["Kiwi is having pancakes."],
            Some("porridge") => &["Kiwi is having porridge."],
            Some("toast") | None => &["Kiwi is having toast."],
            Some("spaghetti") => &["Kiwi is having spaghetti."],
            Some("dumplings") => &["Kiwi is having dumplings."],
            Some("pizza") => &["Kiwi is having pizza."],
            _ => observations(pose),
        },
        _ => observations(pose),
    };
    lines[mix(burrow.earned, 50) % lines.len()]
}

fn observations(pose: &str) -> &'static [&'static str] {
    match pose {
        "k-listens" => &["Kiwi is listening to the rain.", "Rain is pattering on the roof."],
        "k-idles" => &["Kiwi is counting toes.", "Kiwi appears to be doing absolutely nothing.", "Kiwi is studying the ceiling."],
        "k-looks" | "k-behind" | "k-sky" => &["Kiwi is having a very long think.", "Something has caught Kiwi's eye.", "Kiwi is looking up."],
        "k-reads" | "k-reads2" | "k-reads3" | "k-chairreads" | "k-reads-belly" | "l-reads" => {
            &["Kiwi is deep in a book.", "Just one more chapter.", "Kiwi is reading a favourite passage again."]
        }
        "l-turns" => &["Kiwi is turning the page."],
        "l-bookmark" => &["Kiwi is marking the page.", "This looks like a good place to stop."],
        "k-nest-reads" => &["Kiwi is reading in his nest.", "A warm blanket and another chapter."],
        "k-grass-reads" => &["Kiwi has taken his book out into the grass.", "A blade of grass is keeping his place."],
        "k-brush-reads" => &["Kiwi is brushing his beak between paragraphs.", "The toothbrush has stopped moving again."],
        "k-nest-coffee" => &["Kiwi is having coffee in bed.", "Kiwi has taken his coffee back to the nest."],
        "k-dozes" | "k-back" => &["Kiwi has fallen asleep reading.", "Kiwi didn't quite finish the chapter."],
        "l-naps" | "l-dozes" | "k-nest-dozes" => &["Kiwi has fallen asleep halfway through a chapter.", "The book has become a pillow."],
        "l-packs" => &["Kiwi is packing up books to give away."],
        "l-dusts" => &["Kiwi is dusting the books."],
        "l-ladder" | "k-shelves" => &["Kiwi is sorting out the shelves.", "There's room for one more."],
        "k-balances" => &["Kiwi is balancing a stack of books."],
        "k-carries-head" => &["Kiwi has a book on his head."],
        "k-carries-push" | "k-carries-moon" => &["Kiwi is pushing a book across the floor."],
        name if name.starts_with("k-carries") => &["Kiwi is moving a book.", "Another book to find a place for."],
        "k-sleeps-standing" => &["Kiwi has fallen asleep standing up."],
        "k-sleeps-ball" => &["Kiwi has curled up into a little ball."],
        "k-sleepwalks" => &["Kiwi is walking in his sleep."],
        "k-pile" => &["Kiwi is asleep on a stack of books."],
        "k-nest" => &["Kiwi is tucked up in his nest."],
        "k-nest-snail" => &["The snail has found a warm place to rest.", "Kiwi is asleep with a snail on his back."],
        name if name.starts_with("k-sleeps") => &["Kiwi is fast asleep.", "Just the sound of a little snoring.", "Kiwi is sound asleep."],
        name if name.starts_with("k-unpacks") => &["Kiwi is opening a parcel.", "The wrapping is coming off."],
        "k-mends" => &["Kiwi is mending an old blanket."],
        "k-knits" => &["Kiwi is knitting a rug.", "Another row of stitches."],
        "k-folds" => &["Kiwi is folding a paper crane.", "A few more folds and it will be a bird."],
        "k-bow" => &["Some of the wrapping has stuck to Kiwi."],
        "k-box" => &["Kiwi has found a use for the box."],
        "k-sailor" => &["Kiwi has made a paper hat."],
        "k-castle" => &["Kiwi has built a cardboard castle."],
        "k-bubbles" => &["Kiwi is blowing bubbles."],
        "k-digs" => &["Kiwi is digging a tunnel."],
        "k-tunnel" => &["Kiwi is peering into the tunnel."],
        "k-waters" => &["Kiwi is watering the fern."],
        "k-plants" => &["Kiwi is planting a tree."],
        "k-straightens" => &["Kiwi is straightening a picture."],
        "k-sweeps" | "k-sweeps-table" => &["Kiwi is sweeping up paper scraps.", "Kiwi is gathering up loose feathers.", "Kiwi is sweeping the dust out of the corners."],
        "k-trash" => &["Kiwi is taking out the rubbish."],
        "k-paints" => &["Kiwi is painting.", "Another picture for the wall."],
        "k-wash-rug" | "k-wash-old" => &["Kiwi is washing his rug.", "The rug is getting a good soak."],
        "k-dry-rug" | "k-dry-old" => &["Kiwi is hanging the rug out to dry.", "A good breeze for drying the rug."],
        "k-roll" => &["Kiwi is rolling in money."],
        "k-helmet" => &["Kiwi is trying the jar on for size."],
        "k-pay" => &["Kiwi is slipping the coins into an envelope."],
        "k-shop" => &["Kiwi is off to the shops."],
        "k-order" => &["Kiwi is filling out an order form."],
        "k-post" => &["Kiwi is taking an order to the postbox."],
        "k-receipt" => &["Kiwi is checking the receipt."],
        "k-letter" => &["Kiwi is reading a letter."],
        "k-mail" => &["Kiwi is checking the mail."],
        "k-types" => &["Kiwi is typing.", "One key at a time."],
        "k-music" => &["Kiwi is playing the xylophone."],
        "k-records" => &["Kiwi is listening to a record."],
        "k-dances-broom" => &["Kiwi is dancing with the broom."],
        "k-dances" | "k-dances-leap" => &["Kiwi is dancing.", "A little fancy footwork."],
        "k-yoga" | "k-yoga-head" => &["Kiwi is practising yoga.", "That takes some balancing."],
        "k-lifts" => &["Kiwi is lifting weights."],
        "k-standson" => &["The view is better from the stump."],
        "k-perches" => &["Kiwi is perched on the bookcase."],
        "k-upside" => &["Kiwi is looking at things upside down."],
        "k-hero" => &["The blanket makes a fine cape."],
        "k-tent" => &["Kiwi has made a tent."],
        "k-bath" => &["Kiwi is having a bath."],
        "k-brushes" => &["Kiwi is brushing his beak."],
        "k-scratches" => &["Kiwi has an itch."],
        "k-coffee" | "k-coffee-sits" | "k-stumpcoffee" | "k-morning" | "k-dreams" => &["Kiwi is taking a coffee break.", "The coffee is still warm."],
        "k-tea" | "k-tea-table" => &["Kiwi is having tea.", "Time for another cup."],
        "k-eats" | "k-eats-table" | "k-takeout" => &["Kiwi is having takeout."],
        "k-dines" => &["Kiwi has sat down to eat.", "Something good on the table."],
        "k-slurps" => &["Kiwi is slurping noodles."],
        "k-slurps-worms" => &["Kiwi is slurping up worms."],
        "k-slurps-salad" => &["Kiwi is having a salad."],
        "k-cake" => &["Kiwi is having cake."],
        "k-ice" => &["Kiwi is having ice cream."],
        "k-popcorn" => &["Kiwi is catching popcorn.", "Some of the popcorn has got away."],
        "k-puzzle" => &["Kiwi is working on a puzzle."],
        "k-boardgame" => &["Kiwi is playing a board game."],
        "k-worm" => &["Kiwi has spotted a worm."],
        "k-snail" => &["Kiwi has noticed a snail."],
        "k-snail-out" => &["Kiwi is taking the snail outside."],
        "k-spider" => &["Kiwi is taking the spider outside."],
        "k-chases" => &["Kiwi is chasing a butterfly."],
        "k-leaves" => &["Kiwi has dived into the leaves."],
        "k-kite" => &["Kiwi is flying a kite."],
        "k-umbrella" => &["Kiwi is out in the rain."],
        "k-telescope" => &["Kiwi is looking through the telescope."],
        "k-snowkiwi" => &["Kiwi has made a kiwi out of snow."],
        "k-lantern" => &["Kiwi has a lantern."],
        "k-birthday" => &["Another year in the burrow."],
        "k-newyear" => &["Kiwi is ringing in the new year."],
        "k-fire" => &["Kiwi is sitting by the fire."],
        "k-eggs" => &["Kiwi is painting eggs."],
        "k-ghost" => &["A very familiar beak is poking out of that sheet."],
        _ => unreachable!("missing observation for {pose}"),
    }
}

#[test]
fn every_kiwi_drawing_has_an_observation() {
    for part in &super::parts::PARTS {
        if part.name.starts_with("k-") || part.name.starts_with("l-") {
            assert!(!observations(part.name).is_empty());
        }
    }
}
