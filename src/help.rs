//! The help pages, in our own words. A line that begins with `#` is a heading;
//! one that begins with a space keeps its form, 72 characters at most.

pub const PAGES: [(&str, &str); 7] = [
    (
        "Start here",
        "\
You sit at the bottom of the table and North, across from you, is your partner. West and East play \
against you. First side to 500 points wins.

# One hand in four steps
 1  Everyone gets ten cards. Three more lie face down: the kitty.
 2  You bid for the right to name trumps: \"seven hearts\" is a promise
    that you and North will win at least 7 of the 10 tricks.
 3  The highest bidder takes the kitty, puts three cards away and leads.
 4  Ten tricks are played. Promise kept: the bid's points are yours.
    Promise broken: you lose as many.

# What is a trick?
Each player puts down one card. You must play the suit that was led if you have it. The highest card \
of that suit wins, unless somebody who is out of that suit plays a trump. The winner leads next.

Not sure what to do? Press h: the game suggests a bid or a card and says why.",
    ),
    (
        "The cards",
        "\
There are 43 cards: 5 up to ace in the black suits, 4 up to ace in the red ones, and one joker. In \
Australia the joker often shows a kookaburra, so it is also called the bird.

# Trumps, from the top
 Joker
 Right bower    the jack of trumps
 Left bower     the other jack of the same color
 A K Q 10 9 8 7 6 5, and 4 in a red suit

With hearts as trumps the jack of diamonds is the left bower. It is a heart for that hand: it follows \
hearts, and it cannot follow diamonds.

# Other suits
 A K Q J 10 9 8 7 6 5, and 4 in a red suit

The suit that lent its jack to the trumps simply has no jack. Without trumps, every jack is a plain jack.",
    ),
    (
        "Bidding",
        "\
The player to the dealer's left begins, and the turn goes clockwise. Bid higher than the last bid, or \
pass. Once you pass, you are out of the bidding. It ends when one bidder is left. If all four pass, \
the cards are thrown in and the next dealer deals.

# What is higher?
More tricks, or as many tricks in a better suit. The order is ♠ ♣ ♦ ♥ and then no trumps. The table \
shows every bid with its points: right and down is higher.

# Misère: lose every trick
Misère is worth 250. You play alone, North puts the cards down, and one trick is already too many. It \
lies between the sevens and the eights, and it may only be bid over a bid of seven.

Open misère is worth 500: after the first trick your cards lie open for all to see. It lies between \
10♦ and 10♥, and it may be bid at any time.

# The kitty
The winner of the bidding takes the three cards and puts any three away, unseen. Hope for some help \
from them, not for a miracle.",
    ),
    (
        "The joker",
        "\
With trumps the joker is simply the highest trump. Without trumps, and in misère, it is wilder.

# If you won the bidding and hold it
You may give it a suit before the first card. Then it is the highest card of that suit, and follows \
that suit like any other card. In misère that is how to get rid of it: give it a suit you hope to run \
out of the lead in, and throw it on another suit.

# A joker without a suit
It wins the trick it is played to, but:
 -  You may play it to another player's lead only when you have none of
    the suit that was led.
 -  In misère you must play it then. In no trumps you may keep it.
 -  You may lead it and name a suit that the others have to follow. It
    must be a suit that has not been led before.
 -  When all four suits have been led, it cannot be led any more, except
    to the last trick.",
    ),
    (
        "Scoring",
        "
         ♠    ♣    ♦    ♥    NT
    6    40   60   80  100  120       misère        250
    7   140  160  180  200  220       open misère   500
    8   240  260  280  300  320
    9   340  360  380  400  420
   10   440  460  480  500  520

 -  Contract made: its points, and no more for extra tricks. But win all
    ten, and you get at least 250.
 -  Contract failed: you lose its points.
 -  The other side gets 10 for each trick it wins, made or not. In
    misère it gets nothing.

# The end
You win by making a contract that takes you to 500 or more. Points for tricks against a contract are \
never enough: at 510 you still need a bid of your own. Fall to minus 500 and you have lost. \
Australians call that going out the back door.",
    ),
    (
        "House rules",
        "\
Every family plays 500 a little differently. This table keeps to the rules that pagat.com gives for \
Australia. Where people disagree, this is what we play:

 -  Misère needs a bid of seven first. In the settings you can allow it
    at any time, or switch both misères off.
 -  Open misère lies below 10♥. Some rank it higher.
 -  When the others have passed, your last bid stands. Some let you
    raise it.
 -  The contractor may give the joker a suit in no trumps too, not only
    in misère. A joker without a suit may only call for a suit that was
    not led before. Some allow any suit, some none at all.
 -  The defenders always score 10 for a trick. Some stop that at 490.
 -  All ten tricks pay at least 250. Some leave that out.
 -  A misère is over as soon as its player wins a trick, as nothing that
    follows can change the score.",
    ),
    (
        "Keys and story",
        "
 arrows          choose a card or a bid
 Enter           play it, bid it; when others play, hurry them along
 1 to 9, 0       play that card at once; the bid table: go to 6 to 10
 p               pass
 h               a hint, with its reason
 t               the last trick
 f               pace: slow, normal, quick, instant
 m               sound on and off
 q               the menu; your game is saved after every card

# Where it comes from
500 was invented in the United States, out of euchre, and the United States Playing Card Company \
published its rules in 1904. Bridge took its place in most of America. Australia took it to heart: \
there it is called the national card game.

The computer players see only their own cards and what has been played, just like you.",
    ),
];
