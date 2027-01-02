//! What two people compare: a sentence that is easy to call across a room, and as hard to hit by chance as six digits.

/// 32 words for each place.
const WORDS: [&str; 4] = [
    "Bashful Bouncy Cheerful Clumsy Curious Daring Dizzy Dramatic Elegant Fluffy Gloomy Grumpy Heroic Hungry Jolly Lazy Mighty Muddy Nervous Noisy Polite Proud Royal Secret Silly Sleepy Sneaky Spotty Stylish Tiny Wise Wobbly",
    "badgers beavers camels chickens donkeys ducks elephants ferrets flamingos frogs geese giraffes hamsters hedgehogs kiwis koalas lemurs llamas lobsters moles otters owls pandas penguins pigeons pirates robots sloths snails squirrels walruses wizards",
    "admire borrow bury chase collect count decorate deliver draw dust fear guard hide hug inspect invent juggle knit lick lose measure paint polish praise rescue sell smuggle steal stack tickle wash worship",
    "bagpipes balloons biscuits blankets bubbles buttons cactuses candles carrots cheeses clouds cushions doughnuts hats lemons mushrooms noodles pancakes pickles pumpkins puddings rainbows sandwiches slippers socks spoons teapots trumpets turnips umbrellas violins waffles",
];

/// Five bits choose each word.
pub fn sentence(seed: [u8; 4]) -> String {
    let words = WORDS.iter().zip(seed).filter_map(|(words, n)| words.split(' ').nth(usize::from(n % 32)));
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn a_sentence_is_as_good_as_six_digits() {
        for words in WORDS {
            assert_eq!(words.split(' ').collect::<HashSet<_>>().len(), 32);
        }
        assert_eq!(sentence([11, 32, 80, 255]), "Grumpy badgers juggle waffles");
    }
}
