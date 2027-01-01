//! A closer look at the room on show, not necessarily the last pose remembered.

use super::{Burrow, Clock, Room, Tally, above, does, here, in_library, is_night, swimming, whereabouts};

pub(crate) fn observation(burrow: &Burrow, tally: &Tally, clock: &Clock, room: Room, southern: bool) -> &'static str {
    if whereabouts(burrow, tally, clock) != room {
        let away = match room {
            Room::First => ["He's in the library.", "He's gone through to the library.", "He's among the library shelves."],
            Room::Library => ["He's next door.", "He's back in the burrow.", "He's on the other side of the tunnel."],
        };
        return away[super::mix(burrow.earned, 50) % away.len()];
    }
    let pose = match room {
        Room::Library => in_library(burrow, tally, clock),
        Room::First if swimming(burrow, here(burrow, tally)) => {
            let sea = if is_night(clock) {
                ["Fast asleep in a sea of books.", "One more book and a bed of pages."]
            } else {
                ["Swimming in books.", "The books have spilled across the floor."]
            };
            return sea[super::mix(burrow.earned, 50) % sea.len()];
        }
        Room::First => does(burrow, tally, clock, southern),
    };
    if burrow.is_carrying() && !matches!(pose, "k-carries-back" | "k-carries-loop" | "k-carries-unties" | "k-carries-cherish"
        | "k-carries-crescent" | "k-carries-bow") {
        let arrivals = [
            "A new book under his roof.", "A new book for the hoard.", "He's brought home a new book.",
            "One more book for the collection.", "He can't wait to start his new book.", "A new book for the shelves.",
            "This new book might be his favourite.", "The hoard has grown by one book.",
            "He's looking for a spot for his new book.", "He read a little of the new book on the way home.",
            "He's keeping his new book close.", "The new book still smells of ink.",
        ];
        return arrivals[tally.finished % arrivals.len()];
    }
    let lines: &[&str] = match pose {
        "k-waters" if burrow.has("cactus") => &[
            "Just a few drops for the cactus.", "He's watering around the prickles.",
            "The cactus is in flower.", "He waited until the soil was dry.",
        ],
        "k-fern-reads" if burrow.did.contains_key("k-compost") => &[
            "He kept a frond from his first fern.", "The old bookmark is almost transparent now.",
            "A page from the days of the fern.", "He's found a little of his fern between the pages.",
            "The pressed frond still holds its shape.", "He lifts the old stem very gently.",
        ],
        "k-sky" | "k-looks" => {
            let (sky, month) = above(clock, southern);
            match sky {
                "a-night" => match month {
                    12 | 1 | 2 => &["He's looking at the winter stars.", "The stars are bright in the cold sky.", "A frosty night for stargazing.", "The sky looks full of ice crystals."],
                    3..=5 => &["He's watching the spring stars.", "He's tracing a constellation.", "He's found a cluster shaped like a fern.", "A new star over the treetops."],
                    10 | 11 => &["He's watching the autumn sky.", "He's counting stars.", "The stars are coming out earlier.", "More sky between the branches now."],
                    _ => &["He's looking at the summer stars.", "He's joining the dots.", "A warm night for wishing on stars.", "A few faint stars are coming into view."],
                },
                "a-snow" => &[
                    "He's watching the snow fall.", "The snow is coming down very quietly.", "He's trying to follow a single flake.",
                    "The world is losing its edges.",
                ],
                "a-rain" => &[
                    "He's watching the rain.", "He's listening to the rain on the roof.", "He's picking out the loudest raindrop.",
                    "He's watching two drops race.",
                ],
                "a-autumn" => &[
                    "He's watching the leaves fall.", "He's looking up through the autumn leaves.", "He's counting how many leaves turn somersaults.",
                    "That leaf went up instead.",
                ],
                _ => observations(pose),
            }
        }
        "k-sweeps-table" if super::wilted(burrow) => &[
            "He's sweeping up the last petals.", "He's gathering the wilted flowers.",
            "The petals still smell sweet.", "He's saving one petal to press in a book.",
        ],
        "k-sweeps" | "k-sweeps-table" if burrow.corn => &[
            "He's sweeping up popcorn.", "There's still popcorn in the corners.",
            "A few bits of popcorn rolled away.", "He's found a trail of popcorn.",
        ],
        "k-dines" => match burrow.ate.last().map(String::as_str) {
            Some("pancakes") => &[
                "He's having pancakes.", "A whole stack of pancakes for one.", "He's cutting a staircase into the stack.",
                "The bottom one gets all the syrup.",
            ],
            Some("porridge") => &[
                "He's having porridge.", "The porridge is just right.", "He's blowing a furrow in the porridge.",
                "A little warmth all the way down.",
            ],
            Some("toast") | None => &[
                "He's having toast.", "A little toast before the next chapter.", "He's chasing the butter into the corners.",
                "That crunch woke him right up.",
            ],
            Some("spaghetti") => &[
                "He's having spaghetti.", "One very long strand of spaghetti.", "He's trying to find the other end.",
                "He's unravelling his dinner.",
            ],
            Some("dumplings") => &[
                "He's having dumplings.", "He's letting his dumplings cool.", "A little parcel of steam.",
                "He's deciding which dumpling goes first.",
            ],
            Some("pizza") => &[
                "He's having pizza.", "He always saves the crust for last.", "The cheese is still attached.",
                "He's starting at the pointy end.",
            ],
            Some("croissant") => &[
                "A croissant for breakfast.", "Flaky pastry and a lot of crumbs.", "He's taking it apart layer by layer.",
                "Both ends are the best bit.",
            ],
            Some("berries") => &[
                "He's having berries.", "He's saving the ripest berry for last.", "He's sorting them by sweetness.",
                "His beak is turning purple.",
            ],
            Some("kiwi") => &[
                "A little kiwifruit.", "He's counting the rows of seeds.", "A ripe slice of kiwifruit.",
                "He likes the little crunch of the seeds.",
            ],
            Some("sandwich") => &[
                "He's having a sandwich.", "Two slices and everything in between.", "He's tucking the filling back in.",
                "A big bite from the middle.",
            ],
            Some("sushi") => &[
                "He's having sushi.", "A little rice on the end of his beak.", "He's counting the little rolls.",
                "A very tidy lunch until the last bite.",
            ],
            Some("tacos") => &[
                "He's having tacos.", "He's trying to keep the filling in.", "He's starting at one end.",
                "The shell cracked right down the middle.",
            ],
            Some("burger") => &[
                "He's having a burger.", "A sesame seed has stuck to his beak.", "He's working out the best angle.",
                "He may have to eat it in layers.",
            ],
            Some("potato") => &[
                "His potato is still steaming.", "He's waiting for his potato to cool.", "A little cloud of steam escaped.",
                "He's saving the crispy skin.",
            ],
            Some("corn") => &["He's having corn.", "One kernel at a time.", "He's eating it in neat little rows.", "He's turning the cob a little as he goes."],
            Some("melon") => &[
                "A cool slice of melon.", "He's picking out the melon seeds.", "The juice is running down his beak.",
                "He's almost down to the rind.",
            ],
            Some("worms") => &[
                "Worms for supper.", "A favourite meal, still wriggling.", "He's picked the liveliest one.",
                "His dinner is tying itself in knots.",
            ],
            Some("pie") => &[
                "He's having pie.", "A slice of pie between chapters.", "He's made a little window in the crust.",
                "The filling is making a slow escape.",
            ],
            Some("cheese") => &["He's having cheese.", "A little cheese before bed.", "He's nibbling round the edges.", "Just a sliver. Then another."],
            Some("doughnut") => &[
                "A doughnut all to himself.", "He's eating his way around the hole.", "A little sugar on his feathers.",
                "The hole gets bigger with every bite.",
            ],
            _ => observations(pose),
        },
        _ => observations(pose),
    };
    let take = burrow.variant(pose);
    lines[take % lines.len()]
}

fn observations(pose: &str) -> &'static [&'static str] {
    match pose {
        "k-listens" => &[
            "He's listening to the rain.", "Rain is pattering on the roof.", "He's counting the seconds between drips.",
            "The roof is playing his favourite tune.",
        ],
        "k-idles" => &[
            "He's counting his toes.", "He's taking a quiet moment.", "He's studying the ceiling.",
            "He's resting his feet.", "His toes are slowly uncurling.", "He's letting his thoughts wander.",
            "The room is very still.", "He's listening to the sounds above the burrow.",
        ],
        "k-looks" | "k-behind" | "k-sky" => &[
            "A very long think.", "Something has caught his eye.", "He's looking up.",
            "He's lost his place in a daydream.", "An idea is beginning to take shape.", "He's wondering how high a kiwi can jump.",
            "He's thinking about the end of that book.", "He's following a sound overhead.",
        ],
        "k-reads" | "l-reads" => &[
            "He's deep in a book.", "He's starting another chapter.", "He's reading a favourite passage again.",
            "He's lost track of time.", "He's gone back a page.", "He's nearly at his favourite part.",
            "Not a sound but the turn of a page.", "He's reading the small print.", "He's lingering over the last few lines.",
            "His beak follows the words.", "He's trying out voices for the characters.", "He's gone back to check the map.",
            "That sentence made him laugh twice.", "He's reading very slowly to make it last.", "He's sounding out a new word.",
        ],
        "k-reads2" | "k-reads3" => &[
            "He's laid out a few books on the floor.", "He's comparing two versions of the story.", "The next book is already beside him.",
            "He's checking a name in the other book.", "He's left a ribbon where he stopped.", "He's reading his way through a series.",
            "He's keeping a favourite close by.", "He's found the same place on two different maps.", "He's reading a little from each book.",
            "He's back with the first book again.", "He's following a trail of footnotes.", "He's made a reading spot on the floor.",
            "One story has led him to another.", "He's looking up a word he just read.", "He's settled on a book for now.",
        ],
        "k-reads-belly" => &[
            "He's stretched out with a book.", "His feet are in the air.", "The ribbon trails out across the floor.",
            "His toes move a little as he reads.", "He's following a line across the page.", "He's reading right down to the fold.",
            "A long chapter and a good stretch.", "He's lying very still at a turn in the story.", "His beak is almost touching the paper.",
            "He's reading a little further than he meant to.", "The book lies open at a familiar page.", "He's resting between paragraphs.",
            "He's halfway down the left page.", "His feet have gone still.", "He's settled in for a long read.",
        ],
        "k-chairreads" => &[
            "He's reading in the armchair.", "His feet are resting on the seat.", "He's tucked himself into a corner of the chair.",
            "He's leaning back with a favourite book.", "He's reading the first few lines again.", "He's found a comfortable angle.",
            "The chair creaks as he settles in.", "He's keeping his place with a toe.", "He's reading a passage aloud to himself.",
            "He's been in the same spot for a while.", "Only the pages are moving.", "He's watching a story unfold.",
        ],
        "l-turns" => &["He's turning the page.", "A delicate job for the tip of a beak.", "He's easing the corner up.", "Two pages have stuck together."],
        "k-chair-lap" => &[
            "He's spread the book across his knees.", "His beak is halfway down the page.", "The chair is just the right height.",
            "He's reading a line under his breath.", "His toes are tucked under the book.", "He's looking across the fold.",
            "The book lies open in his lap.", "He's smoothing out a crease.", "He's following the curve of the page.",
            "He's almost at the end of the chapter.", "He's paused over a familiar name.", "The pages have settled flat.",
        ],
        "k-chair-star" => &[
            "He's tucked behind a book.", "There's a single star on the cover.", "He's peering over the top.",
            "He's glancing up from his book.", "His toes peek out below the cover.", "He's reading the very top line.",
            "The star catches the light.", "He's raised the book a little closer.", "The book nearly fills his lap.",
            "He's just turned to a new chapter.", "His beak is hidden between the pages.", "He's holding the book wide open.",
        ],
        "k-chair-turns" => &[
            "He's lifting the page by one corner.", "He's turned the book towards the light.", "He's looking ahead at the next picture.",
            "He's turning back to check a name.", "The page is halfway over.", "Just a little flick at the end.",
            "The page curls round his beak.", "He's found the start of the next story.", "The paper rustles against the seat.",
            "He's reading the last line as he turns the page.", "He's turning back to the beginning.", "A little shadow moves across the print.",
        ],
        "k-chair-dozes" => &[
            "The book keeps the light out.", "He's asleep under a roof of pages.", "He's keeping his place with his whole head.",
            "A little snore lifts the cover.", "He fell asleep between two chapters.", "It's very quiet under there.",
        ],
        "k-map" => &[
            "The map folds out twice as far as he expected.", "He's following the river to its source.", "He's looking for a shortcut.",
            "The mountains are right on the fold.", "He's planning a very long walk.", "He's tracing a path between the hills.",
            "The river runs across three folds.", "He's looking for a way over the mountains.", "He's turned the map to face north.",
        ],
        "k-atlas" => &[
            "He's found a drawing of a very small creature.", "He's comparing the pictures.", "He knows that one from the garden.",
            "He's sounding out the Latin names.", "The ribbon leads straight to his favourite page.", "He's studying the little details.",
            "He's looking closely at the wings.", "He's reading the notes under the drawings.", "He's opened the book at the ribbon.",
        ],
        "k-page-turn" => &[
            "He's caught the corner of the page.", "A thin sheet of paper arches up.", "He's halfway through a page turn.",
            "A few more lines before the chapter ends.", "The next page is coming into view.", "He lifts one page at a time.",
            "He's turning back a page to check a name.", "The paper bends under his beak.", "A soft rustle from the rug.",
            "The light shines through the paper.", "He's paused with the page half turned.", "The story carries on overleaf.",
        ],
        "k-fern-reads" => &[
            "A frond from his fern marks the page.", "He's pressing a little leaf between the pages.", "He's found his place by the stem.",
            "The fern fits neatly in the margin.", "He's reading around a row of tiny leaves.", "He's smoothing out the tip of the frond.",
            "A little of the garden in his book.", "He lifts the frond to read the last line.", "His bookmark still smells of earth.",
            "He's laid the stem along the fold.", "The frond has left a faint print.", "He's moving his bookmark on a few pages.",
        ],
        "k-carries-bow" => &[
            "A small bow sits on top of his new book.", "The new book is tied with string.", "He's balancing a book on his back.",
            "The bow bobs as he carries the book.", "His new book is still tied up.", "He's taking small steps with the new book.",
        ],
        "k-carries-crescent" => &[
            "A crescent moon on his new book.", "The new book has a scattering of stars.", "He's carrying a book the colour of night.",
            "A little night sky on the new cover.", "His new book swings as he walks.", "He's brought home a book with a silver moon.",
        ],
        "k-carries-back" => &[
            "The new book is riding home on his back.", "One careful step for the new book.", "His new book came with a bookmark.",
            "He's giving a book a piggyback ride.", "He's nearly got the new book home.", "The new book is slipping a little.",
        ],
        "k-carries-loop" => &[
            "He's brought a new book home by its handle.", "A little heart on his new book.", "The new book swings with every step.",
            "He's carrying the book by a loop.", "A new book in a tiny bag.", "The book hangs from the tip of his beak.",
        ],
        "k-carries-unties" => &[
            "He's untying the bow on a new book.", "One tug and the new book is his.", "He's saving the ribbon from his new book.",
            "Someone wrapped his new book.", "The new book came tied up like a present.", "He's found the loose end on his new book.",
        ],
        "k-carries-cherish" => &[
            "He's giving his new book a cuddle.", "He likes the smell of a new book.", "A quiet hello to the newest book.",
            "The new book feels cool against his cheek.", "He's getting to know his new book.", "He loves this book already.",
        ],
        "l-bookmark" => &[
            "He's marking the page.", "This looks like a good place to stop.", "He's leaving a clue for tomorrow.",
            "A little ribbon marks the spot.",
        ],
        "k-nest-reads" => &[
            "He's reading in his nest.", "A warm blanket and another chapter.", "He's made a little reading nook.",
            "He's tucked the book in too.", "His feet are warm under the blanket.", "The book fits snugly beside him.",
            "He's reading in the hollow of the nest.", "The blanket rustles as he shifts.", "He's settled in with a familiar story.",
        ],
        "k-shelf-reads" => &[
            "He sat down as soon as he found it.", "He only meant to check the first page.", "His toes are keeping the book open.",
            "He hasn't made it very far from the shelf.", "The next volume is within reach.", "He's leaning against a few old favourites.",
            "He's reading where he found the book.", "The bottom shelf is a comfortable backrest.", "He's turned straight to a favourite chapter.",
        ],
        "k-spines-reads" => &[
            "He's reading with his back to the room.", "The pages are just visible over his shoulder.", "He's comparing the two illustrations.",
            "He's found a quiet corner.", "Both pages are full of tiny footprints.", "He's completely absorbed.",
            "He's reading in the lee of the bookcase.", "He's looking from one page to the other.", "The book rests against his feet.",
        ],
        "k-foot-reads" => &[
            "One foot for standing, one for reading.", "He's about to change feet.", "A very steady reading stand.",
            "He's reading beside the chair.", "His toes curl round the spine.", "He shifts his weight as he reads.",
            "The book is balanced on one foot.", "He's bent over a long sentence.", "He barely moves as he reads.",
        ],
        "k-tome-reads" => &[
            "He's reading behind a broad cover.", "His toes are just visible.", "He's picked the big one.",
            "He likes a book he can disappear into.", "It's a long way to the bottom of the page.", "A whole world between those covers.",
        ],
        "k-bank-reads" => &[
            "He's reading by the postbox.", "A comfortable hollow in the bank.", "He's propped the book up on his feet.",
            "He brought a book to wait for the post.", "He's lost track of the clouds.", "There's a tickle of grass under his toes.",
            "He's reading out in the open air.", "A shadow drifts across the page.", "He pauses when the grass rustles.",
            "The book is tilted towards the sky.", "He's reading to the sound of the breeze.", "He's found a dry spot on the bank.",
        ],
        "k-snail-reads" => &[
            "He's reading aloud to the snail.", "The snail is still on the first line.", "They're waiting for the snail to turn the page.",
            "His bookmark is on the move.", "The snail likes the pictures.", "A very small book club.",
        ],
        "k-daisy-reads" => &[
            "He's reading beside a daisy.", "The daisy gets a story too.", "He's found a little shade for his book.",
            "His feet kick at the exciting bits.", "A petal would make a fine bookmark.", "He's settled in among the flowers.",
            "The daisy nods in the breeze.", "He's reading at grass level.", "A stem brushes against his feathers.",
            "He's watching the petals sway between pages.", "The air smells of grass.", "He's stretched out beside the flowers.",
        ],
        "k-stones" => &[
            "He's stacking smooth pebbles.", "The smallest one goes on top.", "He's holding his breath.",
            "A little tower, three stones high.", "He picked out the flattest ones.", "The top stone has stopped rocking.",
        ],
        "k-bubbles-sits" => &[
            "He's caught a bubble on his beak.", "He's keeping very still.", "The world looks round through a bubble.",
            "He's trying to balance the biggest one.", "Two got away.", "He can see the lamp upside down.",
        ],
        "k-folds-boat" => &[
            "He's sailing a paper boat across the rug.", "A gentle push out to sea.", "He's folded himself a little ship.",
            "The paper slides over the rug.", "He's testing the rudder.", "The bow points across the burrow.",
        ],
        "k-dances-ribbon" => &[
            "He's dancing with a ribbon.", "He's drawing loops in the air.", "The ribbon is a beat behind him.",
            "A high kick and a flourish.", "He's nearly managed a figure eight.", "The ribbon curls as he turns.",
        ],
        "k-dandelion" => &[
            "He's blowing on a dandelion.", "A wish for every seed.", "He's watching the little parachutes drift away.",
            "A few seeds are still hanging on.", "The seeds drift over the grass.", "He's following one seed with his eye.",
            "The wind is carrying the seeds away.", "He's blowing very gently.", "A seed brushes past his beak.",
        ],
        "k-pinwheel" => &[
            "He's running with a pinwheel.", "He's making his own breeze.", "It's spinning faster than his feet.",
            "He's racing the wind.", "A little hop to get it going.", "The blades are turning into a blur.",
            "The paper makes a soft rattling sound.", "He's turning to catch the breeze.", "A gust sets the pinwheel spinning.",
        ],
        "k-grass-reads" => &[
            "He's taken his book out into the grass.", "A blade of grass is keeping his place.", "The breeze keeps trying to turn the page.",
            "An ant has walked across the last line.", "He's found a patch of sun for his toes.", "A tiny green bookmark is inching up the page.",
            "The grass bends around the book.", "He's found a sheltered spot to read.", "A beetle is crossing the margin.",
            "He looks up when the wind changes.", "There's a grass seed in the fold.", "He's reading with the sky above him.",
        ],
        "k-brush-reads" => &[
            "He's brushing his beak between paragraphs.", "The toothbrush has stopped moving again.", "One stroke for every word.",
            "He's read the same sentence three times.", "A little foam clings to his beak.",
            "He's paused at the end of a line.", "The brush moves as his eyes follow the words.", "He's nearly finished the page.",
        ],
        "k-nest-coffee" => &[
            "He's having coffee in bed.", "He's taken his coffee back to the nest.", "The smell of coffee fills the nest.",
            "He's warming his feet and his beak.", "Just until the mug is empty.",
        ],
        "k-dozes" => &[
            "He's nodded off beside his book.", "He closed the book before his eyes fell shut.", "He's resting after a long chapter.",
            "His head has tipped forward.", "His feet are still stretched out.", "The book is close beside him.",
            "He's dozing between stories.", "His beak dips a little with each breath.", "He's left the book within reach.",
            "He's still sitting where he finished reading.", "The last page has settled.", "He's asleep with his toes turned up.",
        ],
        "k-back" => &[
            "He's fallen asleep reading.", "He didn't quite finish the chapter.", "He's resting his eyes for a while.",
            "The story is carrying on in his dreams.", "His eyes closed at a comma.", "An open book rests on his belly.",
        ],
        "l-naps" | "l-dozes" | "k-nest-dozes" => &[
            "He's fallen asleep halfway through a chapter.", "The book has become a pillow.", "He's fallen quiet over his book.",
            "A little snore stirs the pages.", "He's dreaming about the story.", "The next page can wait.",
            "He's resting beside the last line he read.", "His breathing has slowed.", "He's asleep between chapters.",
            "He's dreaming of the last page.", "He's settled against the book.", "His beak has come to rest.",
        ],
        "l-packs" => &[
            "He's packing up books to give away.", "A few good books are off to new homes.", "He's slipping a note inside each one.",
            "One last look before they go.",
        ],
        "l-dusts" => &[
            "He's dusting the books.", "A little less dust on the classics.", "Dust is drifting through the lamplight.",
            "A little cloud comes off each spine.",
        ],
        "l-ladder" | "k-shelves" => &[
            "He's sorting out the shelves.", "There's room for one more.", "He's putting the books in order.",
            "He's putting the mysteries together.", "He's found a space beside an old favourite.",
        ],
        "k-balances" => &[
            "He's balancing a stack of books.", "He's taking small steps.", "The top book is wobbling a little.",
            "The heaviest book is at the bottom.",
        ],
        "k-carries-head" => &["He has a book on his head.", "He's balancing a book.", "He's walking very upright.", "He's keeping the cover nice and flat."],
        "k-carries-push" | "k-carries-moon" => &[
            "He's pushing a book across the floor.", "The cover slides over the floor.", "He's nudging the book along.",
            "It's a heavy volume.",
        ],
        name if name.starts_with("k-carries") => &[
            "Another book for the library.", "He's making room on the shelves.", "He's found a gap just its size.",
            "This one gets a spot within reach.",
        ],
        "k-sleeps-standing" => &[
            "He's fallen asleep standing up.", "He's resting on both feet.", "He's stopped halfway to bed.",
            "His eyes closed where he stood.", "He's swaying very gently.", "His beak has dipped towards the floor.",
            "His toes are close together.", "He's quite still on his feet.", "His feathers have fluffed out for the night.",
            "His head bobs once in a while.", "He's breathing softly through his beak.", "He's drifting deeper into sleep.",
        ],
        "k-sleeps-ball" => &[
            "He's curled up into a little ball.", "A ball of feathers, gently snoring.", "He's tucked his toes out of sight.",
            "His feathers rise and fall.", "His beak rests on the floor.", "He's drawn himself up snugly.",
            "A few feathers stir as he breathes.", "He's curled up for the night.", "His feet are warm under his feathers.",
            "He's settled into a round heap.", "His back makes a gentle curve.", "He's sleeping with his head tucked in.",
        ],
        "k-sleepwalks" => &[
            "He's walking in his sleep.", "His eyes are still closed.", "He's taking a stroll through a dream.",
            "His toes brush the floor.", "He's moving very slowly.", "He pauses between steps.",
            "He's wandered a little way from bed.", "His footsteps are very soft.", "He's following a path in his sleep.",
        ],
        "k-pile" => &[
            "He's asleep on a stack of books.", "A tall stack makes a fine bed.", "He's sleeping high above the floor.",
            "He's settled on the top book.", "The books are stacked neatly beneath him.", "He's curled up above the spines.",
        ],
        "k-nest" => &[
            "He's tucked up in his nest.", "Just a beak above the blankets.", "He's made a hollow exactly his shape.",
            "A soft snore comes from the nest.", "He's settled in for the night.", "The blankets are drawn close.",
            "He's sleeping in the warmest part of the nest.", "A few feathers peek out.", "The nest rises and falls a little.",
        ],
        "k-sleeps-back" => &[
            "He's sleeping with both legs in the air.", "He's dreaming belly up.", "His toes twitch when he dreams.",
            "He's rolled onto his back.", "His belly rises with each breath.", "One foot moves a little in his sleep.",
            "His beak lies along the floor.", "His toes curl, then relax.", "He's stretched out for the night.",
            "He's sleeping with his feet up.", "His feathers spread out beneath him.", "He gives a little sigh in his sleep.",
        ],
        "k-sleeps-cap" => &[
            "He's put on his nightcap.", "He's sleeping in his favourite cap.", "His head is tucked into his nightcap.",
            "The cap sits low over his eyes.", "He put his cap on just before he drifted off.", "The nightcap has slipped to one side.",
            "His nightcap is covered in white spots.", "He's keeping warm in his sleep.", "The pompom stirs as he breathes.",
            "He's settled down for a long sleep.", "He's dreaming under his nightcap.", "His cap is snug around his head.",
        ],
        "k-sleeps-melts" => &[
            "He's slowly sliding out of the chair.", "One sleepy beak is nearly on the floor.", "A little lower with every snore.",
            "He's draped over the edge of the seat.", "He's sunk into the chair.", "His feathers brush the edge of the cushion.",
            "He slid down a little as he slept.", "The chair has gone quiet.", "He's stretched across the seat.",
            "He's still fast asleep in the chair.", "He's settled at the very edge.", "His head hangs over the side.",
        ],
        "k-sleeps-pillow" => &[
            "He's found the cool side of the pillow.", "A soft place to rest his beak.", "He's fluffed up the pillow.",
            "His cheek rests against the fabric.", "The pillow has a hollow in the middle.", "He's nestled into a soft corner.",
            "He's drawn the pillow close.", "The pillow muffles a little snore.", "His head has sunk into the pillow.",
            "He's sleeping against a fold in the cloth.", "A feather rests on the pillow.", "He's barely stirred all night.",
        ],
        "k-nest-snail" => &[
            "The snail has found a warm place to rest.", "He's asleep with a snail on his back.", "They're sharing the nest.",
            "The shell rocks gently as he breathes.",
        ],
        "k-sleeps-sitting" => &[
            "He's fallen asleep sitting up.", "His beak tilts towards the ceiling.", "His legs are stretched out in front of him.",
            "He's leaning back in his sleep.", "His toes are pointing up.", "He's breathing in long, even breaths.",
            "His head has tipped back.", "He's dozing with his feet out.", "His toes stir now and then.",
            "He's settled back on his feathers.", "He's resting where he sat down.", "He's very still apart from a little snore.",
        ],
        "k-sleeps" => &[
            "He's fast asleep in the chair.", "Just the sound of a little snoring.", "He's curled against the arm of the chair.",
            "He whistles softly as he breathes out.", "He's dreaming of an enormous worm.", "A feather stirs with every breath.",
            "He's tucked himself into the seat.", "A small snore. A pause. Another small snore.", "His head rests against the arm.",
            "The seat dips a little under him.", "He's sleeping in his reading spot.", "He gives a long, quiet sigh.",
        ],
        name if name.starts_with("k-unpacks") => &[
            "He's opening a parcel.", "The wrapping is coming off.", "He's easing the tape away.",
            "He's saving the good bits of paper.", "He's found the loose end at last.", "He's starting at one corner.",
            "The paper crackles as he pulls.", "He's taking his time over the wrapping.", "He's peering inside his parcel.",
        ],
        "k-mends" => &[
            "He's mending an old blanket.", "A patch should give it another winter.", "A few small stitches to keep the warmth in.",
            "He's working his way along the seam.",
        ],
        "k-knits" => &[
            "He's knitting a rug.", "Another row of stitches.", "The wool slips through his toes.",
            "He's counting stitches under his breath.", "That little loop wasn't in the pattern.",
        ],
        "k-folds" => &[
            "He's folding a paper crane.", "A few more folds and it will be a bird.", "A sharp beak makes a good crease.",
            "He's almost got the wings even.", "He's making a friend out of paper.", "The tricky bit is the tail.",
            "He's smoothing the paper flat.", "The neck is beginning to take shape.", "He folds one corner over the other.",
        ],
        "k-bow" => &[
            "Some of the wrapping has stuck to his feathers.", "He's wearing the bow from the parcel.", "He's kept the ribbon.",
            "The bow rustles when he moves.",
        ],
        "k-box" => &[
            "He's found a use for the box.", "He's kept the box to play in.", "He's settled into the cardboard.",
            "The box is just his size.", "It sounds different inside.",
        ],
        "k-sailor" => &["He's made a paper hat.", "He's imagining a voyage.", "He folded the brim twice.", "He's keeping a lookout for land."],
        "k-castle" => &[
            "He's built a cardboard castle.", "He's looking out over the walls.", "He's imagining a moat around the castle.",
            "He's made a little fort out of the box.",
        ],
        "k-bubbles" => &[
            "He's blowing bubbles.", "He's watching the biggest bubble grow.", "He can see a tiny kiwi in each one.",
            "One almost reached the ceiling.", "He's trying to get two to join up.", "The bubbles drift apart.",
        ],
        "k-digs" => &[
            "He's digging a tunnel.", "A little more room for books.", "The floor plan has grown again.",
            "He's following a particularly soft patch.",
        ],
        "k-tunnel" => &[
            "He's peering into the tunnel.", "He's listening for an echo.", "Someone down there sounds just like him.",
            "He's checking how far the light goes.",
        ],
        "k-brings-fern" => &[
            "He's bringing home a little fern.", "Two new fronds are still curled up.",
            "He's found a spot by the bookcase.", "A very small fern in a very small pot.",
        ],
        "k-compost" => &[
            "He forgot to water the fern. It's off to the compost.", "He's taking the dry fern out to the compost.",
            "The last leaf has curled up. He's going to compost it.", "His old fern will feed the garden.",
        ],
        "k-brings-cactus" => &[
            "He's brought home a cactus in flower.", "This one likes its soil dry.",
            "The cactus is going in the fern's old spot.", "He's carrying the little cactus very carefully.",
        ],
        "k-brings-leafy" => &[
            "Three leaves on his new plant.", "He's made room for another plant.",
            "A little vine to keep the cactus company.", "He's bringing home a little pot of leaves.",
        ],
        "k-watering-can" => &[
            "A few drops on the way to the vine.", "He's bringing water to the plant corner.",
            "The little can is full to the brim.", "A trail of drops leads to the bookcase.",
            "He's tending to the leafy plant.", "A little water for the roots.",
        ],
        "k-waters" => &[
            "He's watering the fern.", "A drink for the fern.", "He says hello to each new frond.",
            "The fern likes a little rain indoors.", "He's spotted a tiny green curl.",
        ],
        "k-flowers" => &[
            "He's brought home flowers.", "A little bunch for the table.", "He picked these on the way home.",
            "He chose them by smell.", "The whole room smells like outside.",
        ],
        "k-plants" => &[
            "He's planting a tree.", "A little shade for future reading.", "He's patting the soil down with his toes.",
            "One day he'll sit underneath it.",
        ],
        "k-straightens" => &[
            "He's straightening a picture.", "He's nudged the frame a little to the left.", "He's checking the angle.",
            "He's lining up the bottom edge.",
        ],
        "k-sweeps" | "k-sweeps-table" => &[
            "He's sweeping up paper scraps.", "He's gathering up loose feathers.", "He's sweeping the dust out of the corners.",
            "He's sweeping along the edge of the rug.", "A small pile is gathering by the broom.",
            "The bristles brush softly across the floor.", "He's sweeping in long strokes.", "He's easing a feather out of the bristles.",
            "He's working his way across the room.", "A little dust lifts in the light.", "He's gathering the last few crumbs.",
        ],
        "k-trash" => &[
            "He's taking out the rubbish.", "He's gathered up the scraps.", "He's tied the bag at the top.",
            "The bag rustles with each step.", "He's carrying the bag by the knot.", "He's finished tidying up.",
            "He's on his way outside.", "The floor is clear again.", "He's taking a bag of scraps out of the burrow.",
            "He's got a firm grip on the knot.", "The bag swings a little as he walks.", "He's heading for the entrance.",
        ],
        "k-paints" => &[
            "He's painting.", "Another picture for the wall.", "He's mixing a very particular shade of grey.",
            "He's filling in a little patch of light.", "He's working on the outline.", "The paint is still wet.",
            "He's pausing to study the picture.", "He's painting in short strokes.", "He's picked out a fine detail.",
            "He's adding a little more shade.", "The picture is taking shape.", "He's looking from the brush to the picture.",
        ],
        "k-wash-rug" | "k-wash-old" => &[
            "He's washing his rug.", "The rug is getting a good soak.", "There goes an old coffee stain.",
            "The water is turning the colour of tea.",
        ],
        "k-dry-rug" | "k-dry-old" => &[
            "He's hanging the rug out to dry.", "A good breeze for drying the rug.", "It's much heavier wet.",
            "He's hoping for that fresh air smell.",
        ],
        "k-roll" => &["He's rolling among the coins.", "He's spread his savings out.", "The coins jingle as he moves.", "He's found a coin under his chin."],
        "k-helmet" => &[
            "He's trying the jar on for size.", "A little echoey in here.", "His breath is fogging up the glass.",
            "The world looks a bit rounder in here.",
        ],
        "k-pay" => &[
            "He's slipping the coins into an envelope.", "Exact change, down to the last coin.", "He counted twice just to hear the clink.",
            "This envelope will need a sturdy stamp.",
        ],
        "k-shop" => &[
            "He's off to the shops.", "He's taken his savings to town.", "He knows exactly which aisle to visit.",
            "He's going the long way past the bookshop.",
        ],
        "k-order" => &[
            "He's filling out an order form.", "One last line for the delivery address.", "He's ticked the box for gift wrapping.",
            "He's writing very small to fit the lines.",
        ],
        "k-post" => &[
            "He's taking an order to the postbox.", "Off to post a very important envelope.", "He's sealed it with a peck.",
            "He hopes he's caught the last collection.",
        ],
        "k-receipt" => &["He's checking the receipt.", "The numbers seem to add up.", "One little tick beside each item.", "He might keep it as a bookmark."],
        "k-letter" => &[
            "He's reading a letter.", "News from a friend.", "The postscript is the best bit.",
            "Someone remembered to draw a little picture.", "He's reading the best bit aloud.",
            "He's reading the letter a second time.", "He's following the loops of the handwriting.", "He knows the writing well.",
        ],
        "k-mail" => &[
            "He's checking the mail.", "Perhaps the post has come.", "A quick peek in the mailbox.",
            "He's hoping for a familiar stamp.", "He thought he heard the flap.",
            "He's listening for the rustle of paper.", "He's looking right to the back.", "He's stopped by the postbox.",
        ],
        "k-types" => &[
            "He's typing.", "One key at a time.", "He's working on the opening sentence.",
            "The return bell is his favourite bit.", "He's written a very short mystery.", "He's starting a fresh line.",
        ],
        "k-music" => &[
            "He's playing the xylophone.", "A tune picked out by beak.", "He's going up the scale and back down.",
            "He's found two notes that sound like rain.", "One last note is still ringing.",
        ],
        "k-records" => &[
            "He's listening to a record.", "One more spin of a favourite record.", "He's waiting for the crackle before the song.",
            "He knows both sides by heart.", "Here comes the little skip.",
        ],
        "k-dances-broom" => &[
            "He's dancing with the broom.", "The broom knows all the steps.", "Sweeping can wait until the song ends.",
            "It's the broom's turn to lead.", "They're waltzing around the dust.",
        ],
        "k-dances-leap" => &[
            "Both feet are off the ground.", "He knows exactly when the chorus starts.", "A little leap in the middle of the song.",
            "He's landed on the beat twice today.", "He's dancing to the radio.",
        ],
        "k-dances" => &[
            "He's dancing.", "A little fancy footwork.", "They're playing his song on the radio.",
            "Left foot, right foot, little hop.", "He made this step up himself.", "His toes knew the tune straight away.",
        ],
        "k-yoga" | "k-yoga-head" => &[
            "He's practising yoga.", "He's finding his balance.", "His breathing is slow and even.",
            "He's holding that pose for three breaths.", "He's settling into a stretch.",
        ],
        "k-lifts" => &["He's lifting weights.", "Training for the heavier books.", "One more for the dictionaries.", "He's counting very slowly."],
        "k-standson" => &[
            "The view is better from the stump.", "He feels a little taller today.", "He can see all the way to the back.",
            "A small step up in the world.",
        ],
        "k-perches" => &[
            "He's perched on the bookcase.", "A bird's-eye view of the burrow.", "He's found the best seat in the house.",
            "He's watching the room from above.",
        ],
        "k-upside" => &[
            "He's looking at things upside down.", "The ceiling makes a funny sort of floor.", "He's letting his thoughts fall out.",
            "Everything looks new this way up.",
        ],
        "k-hero" => &[
            "The blanket makes a fine cape.", "A very small hero stands tall.", "Off to rescue a lost bookmark.",
            "He practised that stance all morning.",
        ],
        "k-tent" => &[
            "He's made a tent.", "A secret reading spot under the blanket.", "The blanket makes a low roof.",
            "The light is softer inside.",
        ],
        "k-bath" => &[
            "He's having a bath.", "Bubbles up to his beak.", "He's making little waves with his toes.",
            "He's soaking until his feet go wrinkly.", "Somewhere under the suds is a bird.",
        ],
        "k-brushes" => &[
            "He's brushing his beak.", "A good scrub, right to the tip.", "He's brushing in small circles.",
            "He's working on the hard-to-reach end.", "Almost shiny enough to see himself.",
            "He's brushing along one side.", "A few bubbles cling to the bristles.", "He's nearly reached the tip.",
        ],
        "k-scratches" => &["He has an itch.", "He's found the spot.", "A feather was pointing the wrong way.", "He's having a little scratch."],
        "k-coffee" | "k-coffee-sits" | "k-stumpcoffee" | "k-morning" | "k-dreams" => &[
            "He's taking a coffee break.", "The coffee is still warm.", "A quiet moment with a mug.",
            "He likes his coffee strong.", "He likes the first sip best.", "He's letting the steam warm his face.",
            "Steam curls over the rim.", "He's waiting for the coffee to cool.", "The room smells of coffee.",
            "He's taking small sips.", "There's a little coffee left in the bottom.", "He's breathing in the scent of roasted beans.",
        ],
        "k-tea" | "k-tea-table" => &[
            "He's having tea with a friend.", "He's pouring another cup.", "Tea for two.",
            "He's pouring the smaller cup first.", "A little gossip over tea.", "They're waiting for it to brew.",
        ],
        "k-eats" | "k-eats-table" | "k-takeout" => &[
            "He's having takeout.", "Dinner has arrived.", "Something delicious in a little carton.",
            "He's checking the corners for one last bite.", "No washing up tonight.",
        ],
        "k-dines" => &[
            "He's sat down to eat.", "Something good on the table.", "A bite between chapters.",
            "He's picked out the best bite.", "A moment to enjoy the smell.",
        ],
        "k-slurps" => &[
            "He's slurping noodles.", "He's found a long noodle.", "He's letting the broth cool.",
            "Steam rises from the bowl.", "He's leaning over his noodles.", "He's easing a knot out of the noodles.",
            "A strand has slipped over the rim.", "He's eating the noodles one at a time.", "He's taking a sip of broth.",
        ],
        "k-slurps-worms" => &["He's slurping up worms.", "A bowl of wriggling worms.", "One is curling over the rim.", "He's picked out a long one."],
        "k-slurps-salad" => &[
            "He's having a salad.", "Something fresh and crunchy.", "He likes the bits that crunch loudest.",
            "He's saving a curly leaf for last.", "He's picking out the tender leaves.", "There's a drop of water on the lettuce.",
        ],
        "k-cake" => &[
            "He's having cake.", "A generous slice for a little bird.", "He's taking tiny bites to make it last.",
            "A little icing on the tip of his beak.",
        ],
        "k-ice" => &["He's having ice cream.", "The ice cream is starting to melt.", "He's chasing a drip down the side.", "His beak has gone quite cold."],
        "k-popcorn" => &[
            "He's catching popcorn.", "A few pieces have landed on the floor.", "He's watching a piece of popcorn fall.",
            "His aim is getting better.", "He likes the little ones best.",
            "The burrow smells of warm popcorn.", "He's tossing the pieces up one at a time.", "A piece has bounced across the rug.",
        ],
        "k-puzzle" => &[
            "He's working on a puzzle.", "That piece must fit somewhere.", "He's trying it upside down.",
            "He's starting with the corners.", "He's been looking for that piece all day.",
        ],
        "k-boardgame" => &[
            "He's playing a board game.", "The hedgehog is a worthy opponent.", "The hedgehog is thinking several moves ahead.",
            "They've agreed to a rematch.", "He's quietly counting spaces.",
        ],
        "k-worm" => &[
            "He's spotted a worm.", "A little tug in the grass.", "The worm is wriggling.", "He's getting a good grip with his toes.",
            "He's leaning back a little.", "The soil is soft here.", "He heard something moving under the grass.", "He's found a long one.",
        ],
        "k-snail" => &["He's noticed a snail.", "A visitor with a house of its own.", "He's slowed down to say hello.", "He's watching the feelers move."],
        "k-snail-out" => &[
            "He's taking the snail outside.", "They're heading towards the postbox.", "He's walking carefully with the snail.",
            "He's taking the scenic route for his friend.",
        ],
        "k-spider" => &[
            "He's taking the spider outside.", "A new spot for a little web.", "The spider is hanging by a thread.",
            "He's looking for a good pair of twigs.",
        ],
        "k-chases" => &[
            "He's chasing a butterfly.", "The butterfly is just ahead.", "He's following the zigzags.", "It circled back towards him.",
            "He's watching the wings open and close.", "The butterfly dips towards the grass.", "He's keeping pace with it.", "A flutter just beyond his beak.",
        ],
        "k-leaves" => &["He's dived into the leaves.", "Two feet stick out of the leaves.", "He's found the crunchiest spot.", "The leaves are still settling."],
        "k-kite" => &[
            "He's flying a kite.", "Just enough wind for a flight.", "The wind is tugging back.", "He's letting out a little more string.",
            "The kite is climbing slowly.", "He's watching the tail move in the wind.", "The string has gone taut.", "He's facing into the breeze.",
        ],
        "k-umbrella-walk" => &[
            "He's taking his umbrella for a walk.", "The wind keeps trying to steer.", "He's got the angle just right.",
            "The rain sounds different under here.", "He's walking to the beat of the drops.", "A little roof to take along.",
        ],
        "k-splash" => &[
            "He's jumping into a puddle.", "He's trying to splash higher than his beak.", "The ripples are racing to the edge.",
            "He's found the deepest bit.", "One more jump before the rain stops.", "His reflection just fell to pieces.",
        ],
        "k-snowball" => &[
            "He's rolling a snowball.", "It started out the size of a pea.", "It's picking up speed.",
            "He's making a very round friend.", "Each turn leaves a wider track.", "He's nearly run out of hill.",
        ],
        "k-snowflake" => &[
            "He's caught a snowflake.", "Six little branches on the end of his beak.", "His scarf is keeping the rest of him warm.",
            "He's trying not to breathe on it.", "He's looking for two that match.", "A tiny star, just for a moment.",
        ],
        "k-umbrella" => &[
            "He's out in the rain.", "A dry beak and very wet feet.", "He's listening to the patter overhead.",
            "He's taking the route with the most puddles.",
        ],
        "k-telescope" => &[
            "He's looking through the telescope.", "A closer look at the stars.", "He's looking for a star to name.",
            "One eye on a very distant world.",
        ],
        "k-snowkiwi" => &[
            "A self-portrait in snow.", "He's made a kiwi out of snow.", "He's got the beak just right.",
            "He's patting the snow into shape.",
        ],
        "k-lantern" => &["He has a lantern.", "A little light for the new moon.", "He's brought a little moon of his own.", "A warm glow for a dark night."],
        "k-birthday" => &["Another year in the burrow.", "He's making a wish.", "He's keeping the wish to himself.", "A whole year of turning pages."],
        "k-newyear" => &[
            "He's ringing in the new year.", "A new year of books ahead.", "He's made a resolution to read in bed.",
            "The first chapter of a brand new year.",
        ],
        "k-fire" => &["He's sitting by the fire.", "Warm toes by the fire.", "He's turning to warm the other side.", "A little spark has caught his eye."],
        "k-eggs" => &["He's painting eggs.", "Each egg gets its own pattern.", "He's running out of room for spots.", "He's trying stripes on the next one."],
        "k-ghost" => &[
            "A very familiar beak is poking out of that sheet.", "A small ghost with suspiciously familiar feet.", "A haunting little peep.",
            "He's practising his scariest shuffle.",
        ],
        _ => unreachable!("missing observation for {pose}"),
    }
}

#[test]
fn every_kiwi_drawing_has_an_observation() {
    for part in &super::parts::PARTS {
        if part.name.starts_with("k-") || part.name.starts_with("l-") {
            let lines = observations(part.name);
            assert!(lines.len() >= 4, "{}", part.name);
            for (i, line) in lines.iter().enumerate() {
                assert!(!lines[..i].contains(line), "{}: {line}", part.name);
            }
        }
    }
}
