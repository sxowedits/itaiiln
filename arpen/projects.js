// Edit this file to change the site's content.
// Order here is the order on the page. Images live in work/<file>.jpg,
// with a square crop in tiles/<file>.jpg for the opening spiral (skipped when spiral: false).
// size is the picture's width and height, so the page keeps its place while pictures load.
const PROJECTS = [
  { file: 'cupnoodles', size: [982, 1200], client: 'Cup Noodles', title: 'I’m just warmin’ up', type: 'Food and drink', photo: 'Dana Hursey' },
  { file: 'nike', size: [1050, 1200], client: 'Nike', title: 'Livestrong portrait', type: 'Fashion and beauty', photo: 'Andreas Franke' },
  { file: 'checkout', size: [717, 525], client: 'Cisco Systems', title: 'Proceed to checkout', type: 'Business and tech', photo: 'David Harriman' },
  { file: 'hennessy', size: [1153, 1152], client: 'Hennessy', title: 'In good company', type: 'Food and drink', photo: 'Anders Overgaard' },
  { file: 'denim', size: [405, 640], moving: true, client: 'Hudson Jeans', title: 'Spring collection', type: 'Fashion and beauty', photo: 'Lauren Loncar' },
  { file: 'mandarin', size: [1297, 850], client: 'Mandarin Oriental', title: 'He’s a fan: Morgan Freeman', type: 'Home and travel', photo: 'Mary McCartney' },
  { file: 'slap', size: [640, 480], client: 'Motorola', title: 'Slap Mother Nature in the face', type: 'Business and tech', photo: 'Ari Magg' },
  { file: 'bareminerals', size: [621, 786], client: 'Bare Minerals', title: 'Ready Foundation', type: 'Fashion and beauty', photo: 'Warwick Saint' },
  { file: 'deans', size: [927, 1200], client: 'Dean’s', title: 'Real dippers', type: 'Food and drink', photo: 'Dana Hursey' },
  { file: 'motorola2', size: [640, 480], client: 'Motorola', title: 'Grab life by the calls', type: 'Business and tech', photo: 'Ari Magg' },
  { file: 'beach', size: [800, 509], client: 'Delta and American Express', title: 'Gold card on the beach', type: 'Home and travel', photo: 'Kevin Steele' },
  { file: 'gapholiday', size: [744, 1140], client: 'Gap Factory', title: 'Holiday', type: 'Fashion and beauty', photo: 'David LaChapelle' },
  { file: 'gap', size: [800, 1200], client: 'Gap Factory', title: '#ExclusivelyStyled', type: 'Fashion and beauty', photo: 'Robert Ascroft' },
  { file: 'subzero', size: [924, 1200], client: 'Sub-Zero and Wolf', title: 'Imagine yourself in the kitchen', type: 'Home and travel', photo: 'Joe Schmelzer' },
  { file: 'letsbrew', size: [1587, 1200], client: 'Keurig', title: 'Let’s get brewing', type: 'Food and drink', photo: 'Jim Purdum' },
  { file: 'chamilia', size: [575, 699], client: 'Chamilia', title: 'To be continued', type: 'Fashion and beauty', photo: 'Paul Costello' },
  { file: 'att', size: [654, 1160], client: 'AT&T', title: 'You compromised on the living room', type: 'Business and tech', photo: 'David Harriman' },
  { file: 'cupnoodles2', size: [982, 1200], client: 'Cup Noodles', title: 'I’m just warmin’ up, second ad', type: 'Food and drink', photo: 'Dana Hursey' },
  { file: 'cisco', size: [843, 575], client: 'Cisco', title: 'When roads talk to lights', type: 'Business and tech' },
  { file: 'allegra', size: [427, 516], client: 'Allegra', title: 'After Allegra, her face lights up', type: 'Health', photo: 'Rennie Solis' },
  { file: 'embassy', size: [900, 1200], client: 'Embassy Suites', title: 'She’s a picky eater', type: 'Home and travel', photo: 'JJ Sulin' },
  { file: 'silver', size: [1600, 665], client: 'Silver Jeans', title: 'The Blues', type: 'Fashion and beauty', photo: 'Matt Beard' },
  { file: 'rosatello', size: [1600, 1084], client: 'Rosatello', title: 'Always a sweet escape', type: 'Food and drink' },
  { file: 'target', size: [779, 391], client: 'Target', title: 'Threshold: a dash of inspiration', type: 'Home and travel', photo: 'Maura McEvoy' },
  { file: 'dory', size: [768, 1024], client: 'Pirate’s Booty', title: 'Arrr you ready to find adventure?', type: 'Food and drink', photo: 'Lucy Schaeffer' },
  { file: 'buxom', size: [1005, 506], client: 'Buxom', title: 'It’s getting hot in here', type: 'Fashion and beauty', photo: 'Rennie Solis' },
  { file: 'rail', size: [750, 1009], client: 'LaSalle Bank', title: 'You can almost hear the money rusting', type: 'Business and tech' },
  { file: 'timberland', size: [733, 450], client: 'Timberland', title: 'Beware, the screensaver cares not', type: 'Fashion and beauty', photo: 'David Harriman' },
  { file: 'horchata', size: [378, 480], moving: true, client: 'The Coffee Bean & Tea Leaf', title: 'Wake up your horchata', type: 'Food and drink', photo: 'Dana Hursey' },
  { file: 'jdrf', size: [1229, 502], client: 'Junior Diabetes Research Foundation', title: 'Encapsulation', type: 'Health', photo: 'Kevin Steele' },
  { file: 'thinkthin', size: [600, 500], moving: true, client: 'thinkThin', title: 'thinkThin presents', type: 'Food and drink' },
  { file: 'lyrica', size: [567, 756], client: 'Lyrica', title: 'Is pain keeping you out of the game?', type: 'Health', photo: 'Gail Albert Halaban' },
  { file: 'keurig', size: [886, 1200], client: 'Keurig', title: 'One-hand wonder', type: 'Food and drink', photo: 'Danny Zapalac' },
  { file: 'montana', size: [700, 372], client: 'Montana Meth', title: 'No one ever thinks they’ll wake up here', type: 'Health', photo: 'David Harriman', spiral: false },
  { file: 'playroom', size: [1600, 998], client: 'Lovesac', title: 'They just can’t hurt this thing', type: 'Home and travel', photo: 'Karen Kuehn' }
];

const CLIENTS = ["Abbott", "Abbvie", "Allergen", "American Express", "Amgen", "Asics", "AstraZeneca", "AT&T", "B&G Foods", "Bare Escentuals", "Bayer", "Biogen", "Bon Apetit", "Bristol-Myers Squibb", "Bugaboo", "Buxom", "Charmilla", "Cisco", "Coffee Bean & Tea Leaf", "Coca-Cola", "Dave & Busters", "Delta", "Education First", "Eli Lilly", "Embassy Suites", "Expedia", "Four Seasons", "GAP", "Genentech", "GlaxoSmithKline", "Google", "Honda", "HP", "Hudson Jeans", "Ikea", "Johnson & Johnson", "Kellogg's", "Keurig", "Kimberly-Clark", "Kraft", "LA Times", "Land's End", "Levi's", "Marriott", "Mastercard", "Merck", "MetLife", "MGM Grand", "Miller", "Mutual of Omaha", "Nestle", "Neiman Marcus", "Nike", "Nissin Foods", "Norwegian Cruise Line", "Novartis", "Novo Nordisk", "Ouidad", "Palm Springs Tourism", "Pfizer", "Procter & Gamble", "Purina", "Revlon", "Roche", "Sando", "Sanofi", "Samsung", "Schwinn", "Shire", "Silver Jeans Co", "Sonic Health", "Sony", "Stella and Dot", "Stryker", "SubZero", "Sun Pharmaceutical", "Target", "Toyota", "Tyson Foods", "UnitedHealthcare", "United States Tennis Association", "Ventura Foods", "Vi Properties", "Visa", "Walmart", "Wrangler", "Yahoo!"];
const AGENCIES = ["22 Squared", "72andsunny", "AgencyRx", "Arc Worldwide", "BBDO", "Biolumia", "Berlin Cameron", "Conde Nast", "Creative-I", "Crispin Porter & Bogusky", "DDB", "DEEP", "Deutsch", "Digitas", "Disney", "FCB", "Goodby Silverstein & Partners", "Green Mountain Coffee Group", "Grey", "GSW", "Hill Holliday", "Havas", "High Wide & Handsome", "Intercommunications", "Ignited LA", "Integer", "Kaplan Thaler Group", "Juice Pharma", "JWT", "Kirshenbaum Bond Senecal & Partners", "Link 9", "Leo Burnett", "Ogilvy", "McCann", "McGarry Bowen", "Omnicom", "Patient Marketing Group", "Pitch", "Publicis", "Rapp", "Saatchi & Saatchi", "Saatchi Healthcare", "Snow Companies", "TBWA", "The Marketing Store", "The Martin Agency", "The Richards Group", "Twoxfour", "Wieden & Kennedy", "Wunderman", "Y&R"];
const PHOTOGRAPHERS = ["Abbey Drucker", "Allen Birnbach", "Alex Telfer", "Anders Overgaard", "Andreas Franke", "Andrew Heatherington", "Anna Palma", "Ari Magg", "Ben Rosenzweig", "Bill Cahill", "Blaise Hayward", "Bob Stevens", "Brandon Jernigan", "Catalina Kulczar", "Chad Ress", "Christoph Morlinghaus", "Clayton Hauck", "Chloe Mallett", "Cynthia Perez", "Dana Hursey", "Daniel Goldwasser", "Danny Zapalac", "David Harriman", "David LaChapelle", "David Tsay", "David Sykes", "Denis Rouvre", "Dennis Welsh", "Doug Menuez", "Embry Rucker", "Eric Piasecki", "Erica McConnell", "Erica Shires", "Flynn Larsen", "Franco Vogt", "Gail Albert Halaban", "Georgia Kokolis", "Heidi Gutman", "Hugh Hartshorne", "Hugh Stewart", "Jim Hughes", "Jim Purdum", "James Chiang", "James Merrell", "Joe Schmelzer", "JJ Sulin", "Joe Keller", "Jorge Salas", "Karen Kuehn", "Kevin Steele", "Lauren Loncar", "Laurie Frankel", "Lucy Schaeffer", "Marcus Nillson", "Mary McCartney", "Matt Beard", "Matthew Welch", "Michael Clark", "Mikkel Vang", "Montalbetti & Campbell", "Nigel Parry", "Maura McEvoy", "Paul Barbera", "Paul Costello", "Poby", "Rennie Solis", "Robert Ascroft", "Steve Erle", "Sue Parkhill", "Robert Adamo", "Robert Whitman", "Thayer Allyson Gowdy", "Thirza Schaap", "Walter Smith", "Warwick Saint", "Williams & Hirakawa"];
