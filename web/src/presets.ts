export interface RegionPreset {
  code: string
  flag: string
  zh: string
  en: string
  pinned?: boolean
  cities?: { zh: string; en: string }[]
}

export const CURRENCY_PRESETS = ['CNY', 'USD', 'EUR', 'JPY', 'HKD', 'SGD', 'GBP'] as const
export const DEFAULT_CURRENCY = 'CNY'

// Pinned common VPS regions first, followed by full ISO-3166-1 country/territory list.
export const REGION_PRESETS: RegionPreset[] = [
  // --- Pinned (24 common regions) ---
  {
    code: 'CN',
    flag: '🇨🇳',
    zh: '中国大陆',
    en: 'China',
    pinned: true,
    cities: [
      { zh: '北京', en: 'Beijing' },
      { zh: '上海', en: 'Shanghai' },
      { zh: '广州', en: 'Guangzhou' },
      { zh: '深圳', en: 'Shenzhen' },
      { zh: '杭州', en: 'Hangzhou' },
      { zh: '成都', en: 'Chengdu' },
      { zh: '武汉', en: 'Wuhan' },
      { zh: '西安', en: 'Xian' },
      { zh: '重庆', en: 'Chongqing' },
      { zh: '天津', en: 'Tianjin' },
      { zh: '南京', en: 'Nanjing' },
      { zh: '苏州', en: 'Suzhou' },
      { zh: '青岛', en: 'Qingdao' },
      { zh: '长沙', en: 'Changsha' },
      { zh: '郑州', en: 'Zhengzhou' },
      { zh: '厦门', en: 'Xiamen' },
      { zh: '福州', en: 'Fuzhou' },
    ],
  },
  {
    code: 'HK',
    flag: '🇭🇰',
    zh: '香港',
    en: 'Hong Kong',
    pinned: true,
    cities: [{ zh: '香港', en: 'Hong Kong' }],
  },
  {
    code: 'TW',
    flag: '🇹🇼',
    zh: '台湾',
    en: 'Taiwan',
    pinned: true,
    cities: [
      { zh: '台北', en: 'Taipei' },
      { zh: '高雄', en: 'Kaohsiung' },
      { zh: '台中', en: 'Taichung' },
    ],
  },
  {
    code: 'JP',
    flag: '🇯🇵',
    zh: '日本',
    en: 'Japan',
    pinned: true,
    cities: [
      { zh: '东京', en: 'Tokyo' },
      { zh: '大阪', en: 'Osaka' },
      { zh: '名古屋', en: 'Nagoya' },
      { zh: '福冈', en: 'Fukuoka' },
      { zh: '札幌', en: 'Sapporo' },
    ],
  },
  {
    code: 'KR',
    flag: '🇰🇷',
    zh: '韩国',
    en: 'South Korea',
    pinned: true,
    cities: [
      { zh: '首尔', en: 'Seoul' },
      { zh: '釜山', en: 'Busan' },
    ],
  },
  {
    code: 'SG',
    flag: '🇸🇬',
    zh: '新加坡',
    en: 'Singapore',
    pinned: true,
    cities: [{ zh: '新加坡', en: 'Singapore' }],
  },
  {
    code: 'US',
    flag: '🇺🇸',
    zh: '美国',
    en: 'United States',
    pinned: true,
    cities: [
      { zh: '洛杉矶', en: 'Los Angeles' },
      { zh: '圣何塞', en: 'San Jose' },
      { zh: '西雅图', en: 'Seattle' },
      { zh: '达拉斯', en: 'Dallas' },
      { zh: '芝加哥', en: 'Chicago' },
      { zh: '纽约', en: 'New York' },
      { zh: '迈阿密', en: 'Miami' },
      { zh: '亚特兰大', en: 'Atlanta' },
      { zh: '凤凰城', en: 'Phoenix' },
      { zh: '阿什本', en: 'Ashburn' },
      { zh: '波特兰', en: 'Portland' },
      { zh: '丹佛', en: 'Denver' },
    ],
  },
  {
    code: 'DE',
    flag: '🇩🇪',
    zh: '德国',
    en: 'Germany',
    pinned: true,
    cities: [
      { zh: '法兰克福', en: 'Frankfurt' },
      { zh: '慕尼黑', en: 'Munich' },
      { zh: '柏林', en: 'Berlin' },
      { zh: '纽伦堡', en: 'Nuremberg' },
      { zh: '杜塞尔多夫', en: 'Dusseldorf' },
    ],
  },
  {
    code: 'GB',
    flag: '🇬🇧',
    zh: '英国',
    en: 'United Kingdom',
    pinned: true,
    cities: [
      { zh: '伦敦', en: 'London' },
      { zh: '曼彻斯特', en: 'Manchester' },
      { zh: '爱丁堡', en: 'Edinburgh' },
    ],
  },
  {
    code: 'FR',
    flag: '🇫🇷',
    zh: '法国',
    en: 'France',
    pinned: true,
    cities: [
      { zh: '巴黎', en: 'Paris' },
      { zh: '马赛', en: 'Marseille' },
      { zh: '斯特拉斯堡', en: 'Strasbourg' },
    ],
  },
  {
    code: 'NL',
    flag: '🇳🇱',
    zh: '荷兰',
    en: 'Netherlands',
    pinned: true,
    cities: [
      { zh: '阿姆斯特丹', en: 'Amsterdam' },
      { zh: '鹿特丹', en: 'Rotterdam' },
    ],
  },
  {
    code: 'CA',
    flag: '🇨🇦',
    zh: '加拿大',
    en: 'Canada',
    pinned: true,
    cities: [
      { zh: '多伦多', en: 'Toronto' },
      { zh: '温哥华', en: 'Vancouver' },
      { zh: '蒙特利尔', en: 'Montreal' },
    ],
  },
  {
    code: 'AU',
    flag: '🇦🇺',
    zh: '澳大利亚',
    en: 'Australia',
    pinned: true,
    cities: [
      { zh: '悉尼', en: 'Sydney' },
      { zh: '墨尔本', en: 'Melbourne' },
      { zh: '布里斯班', en: 'Brisbane' },
      { zh: '珀斯', en: 'Perth' },
    ],
  },
  {
    code: 'IN',
    flag: '🇮🇳',
    zh: '印度',
    en: 'India',
    pinned: true,
    cities: [
      { zh: '孟买', en: 'Mumbai' },
      { zh: '班加罗尔', en: 'Bengaluru' },
      { zh: '新德里', en: 'New Delhi' },
      { zh: '金奈', en: 'Chennai' },
    ],
  },
  {
    code: 'VN',
    flag: '🇻🇳',
    zh: '越南',
    en: 'Vietnam',
    pinned: true,
    cities: [
      { zh: '胡志明市', en: 'Ho Chi Minh City' },
      { zh: '河内', en: 'Hanoi' },
    ],
  },
  {
    code: 'TH',
    flag: '🇹🇭',
    zh: '泰国',
    en: 'Thailand',
    pinned: true,
    cities: [{ zh: '曼谷', en: 'Bangkok' }],
  },
  {
    code: 'MY',
    flag: '🇲🇾',
    zh: '马来西亚',
    en: 'Malaysia',
    pinned: true,
    cities: [
      { zh: '吉隆坡', en: 'Kuala Lumpur' },
      { zh: '新山', en: 'Johor Bahru' },
    ],
  },
  {
    code: 'PH',
    flag: '🇵🇭',
    zh: '菲律宾',
    en: 'Philippines',
    pinned: true,
    cities: [{ zh: '马尼拉', en: 'Manila' }],
  },
  {
    code: 'ID',
    flag: '🇮🇩',
    zh: '印度尼西亚',
    en: 'Indonesia',
    pinned: true,
    cities: [{ zh: '雅加达', en: 'Jakarta' }],
  },
  {
    code: 'RU',
    flag: '🇷🇺',
    zh: '俄罗斯',
    en: 'Russia',
    pinned: true,
    cities: [
      { zh: '莫斯科', en: 'Moscow' },
      { zh: '圣彼得堡', en: 'Saint Petersburg' },
      { zh: '新西伯利亚', en: 'Novosibirsk' },
      { zh: '海参崴', en: 'Vladivostok' },
    ],
  },
  {
    code: 'TR',
    flag: '🇹🇷',
    zh: '土耳其',
    en: 'Turkey',
    pinned: true,
    cities: [
      { zh: '伊斯坦布尔', en: 'Istanbul' },
      { zh: '安卡拉', en: 'Ankara' },
    ],
  },
  {
    code: 'BR',
    flag: '🇧🇷',
    zh: '巴西',
    en: 'Brazil',
    pinned: true,
    cities: [
      { zh: '圣保罗', en: 'Sao Paulo' },
      { zh: '里约热内卢', en: 'Rio de Janeiro' },
    ],
  },
  {
    code: 'ZA',
    flag: '🇿🇦',
    zh: '南非',
    en: 'South Africa',
    pinned: true,
    cities: [
      { zh: '约翰内斯堡', en: 'Johannesburg' },
      { zh: '开普敦', en: 'Cape Town' },
    ],
  },
  {
    code: 'AE',
    flag: '🇦🇪',
    zh: '阿联酋',
    en: 'United Arab Emirates',
    pinned: true,
    cities: [
      { zh: '迪拜', en: 'Dubai' },
      { zh: '阿布扎比', en: 'Abu Dhabi' },
    ],
  },

  // --- Remaining ISO-3166-1 countries & territories ---
  { code: 'AF', flag: '🇦🇫', zh: '阿富汗', en: 'Afghanistan' },
  { code: 'AL', flag: '🇦🇱', zh: '阿尔巴尼亚', en: 'Albania' },
  { code: 'DZ', flag: '🇩🇿', zh: '阿尔及利亚', en: 'Algeria' },
  { code: 'AD', flag: '🇦🇩', zh: '安道尔', en: 'Andorra' },
  { code: 'AO', flag: '🇦🇴', zh: '安哥拉', en: 'Angola' },
  { code: 'AG', flag: '🇦🇬', zh: '安提瓜和巴布达', en: 'Antigua and Barbuda' },
  { code: 'AR', flag: '🇦🇷', zh: '阿根廷', en: 'Argentina', cities: [{ zh: '布宜诺斯艾利斯', en: 'Buenos Aires' }] },
  { code: 'AM', flag: '🇦🇲', zh: '亚美尼亚', en: 'Armenia' },
  { code: 'AT', flag: '🇦🇹', zh: '奥地利', en: 'Austria', cities: [{ zh: '维也纳', en: 'Vienna' }] },
  { code: 'AZ', flag: '🇦🇿', zh: '阿塞拜疆', en: 'Azerbaijan' },
  { code: 'BS', flag: '🇧🇸', zh: '巴哈马', en: 'Bahamas' },
  { code: 'BH', flag: '🇧🇭', zh: '巴林', en: 'Bahrain' },
  { code: 'BD', flag: '🇧🇩', zh: '孟加拉国', en: 'Bangladesh' },
  { code: 'BB', flag: '🇧🇧', zh: '巴巴多斯', en: 'Barbados' },
  { code: 'BY', flag: '🇧🇾', zh: '白俄罗斯', en: 'Belarus' },
  { code: 'BE', flag: '🇧🇪', zh: '比利时', en: 'Belgium', cities: [{ zh: '布鲁塞尔', en: 'Brussels' }] },
  { code: 'BZ', flag: '🇧🇿', zh: '伯利兹', en: 'Belize' },
  { code: 'BJ', flag: '🇧🇯', zh: '贝宁', en: 'Benin' },
  { code: 'BT', flag: '🇧🇹', zh: '不丹', en: 'Bhutan' },
  { code: 'BO', flag: '🇧🇴', zh: '玻利维亚', en: 'Bolivia' },
  { code: 'BA', flag: '🇧🇦', zh: '波黑', en: 'Bosnia and Herzegovina' },
  { code: 'BW', flag: '🇧🇼', zh: '博茨瓦纳', en: 'Botswana' },
  { code: 'BN', flag: '🇧🇳', zh: '文莱', en: 'Brunei' },
  { code: 'BG', flag: '🇧🇬', zh: '保加利亚', en: 'Bulgaria', cities: [{ zh: '索非亚', en: 'Sofia' }] },
  { code: 'BF', flag: '🇧🇫', zh: '布基纳法索', en: 'Burkina Faso' },
  { code: 'BI', flag: '🇧🇮', zh: '布隆迪', en: 'Burundi' },
  { code: 'CV', flag: '🇨🇻', zh: '佛得角', en: 'Cabo Verde' },
  { code: 'KH', flag: '🇰🇭', zh: '柬埔寨', en: 'Cambodia', cities: [{ zh: '金边', en: 'Phnom Penh' }] },
  { code: 'CM', flag: '🇨🇲', zh: '喀麦隆', en: 'Cameroon' },
  { code: 'CF', flag: '🇨🇫', zh: '中非', en: 'Central African Republic' },
  { code: 'TD', flag: '🇹🇩', zh: '乍得', en: 'Chad' },
  { code: 'CL', flag: '🇨🇱', zh: '智利', en: 'Chile', cities: [{ zh: '圣地亚哥', en: 'Santiago' }] },
  { code: 'CO', flag: '🇨🇴', zh: '哥伦比亚', en: 'Colombia', cities: [{ zh: '波哥大', en: 'Bogota' }] },
  { code: 'KM', flag: '🇰🇲', zh: '科摩罗', en: 'Comoros' },
  { code: 'CG', flag: '🇨🇬', zh: '刚果（布）', en: 'Congo' },
  { code: 'CD', flag: '🇨🇩', zh: '刚果（金）', en: 'Congo (DRC)' },
  { code: 'CR', flag: '🇨🇷', zh: '哥斯达黎加', en: 'Costa Rica' },
  { code: 'CI', flag: '🇨🇮', zh: '科特迪瓦', en: "Cote d'Ivoire" },
  { code: 'HR', flag: '🇭🇷', zh: '克罗地亚', en: 'Croatia' },
  { code: 'CU', flag: '🇨🇺', zh: '古巴', en: 'Cuba' },
  { code: 'CY', flag: '🇨🇾', zh: '塞浦路斯', en: 'Cyprus' },
  { code: 'CZ', flag: '🇨🇿', zh: '捷克', en: 'Czechia', cities: [{ zh: '布拉格', en: 'Prague' }] },
  { code: 'DK', flag: '🇩🇰', zh: '丹麦', en: 'Denmark', cities: [{ zh: '哥本哈根', en: 'Copenhagen' }] },
  { code: 'DJ', flag: '🇩🇯', zh: '吉布提', en: 'Djibouti' },
  { code: 'DM', flag: '🇩🇲', zh: '多米尼克', en: 'Dominica' },
  { code: 'DO', flag: '🇩🇴', zh: '多米尼加', en: 'Dominican Republic' },
  { code: 'EC', flag: '🇪🇨', zh: '厄瓜多尔', en: 'Ecuador' },
  { code: 'EG', flag: '🇪🇬', zh: '埃及', en: 'Egypt', cities: [{ zh: '开罗', en: 'Cairo' }] },
  { code: 'SV', flag: '🇸🇻', zh: '萨尔瓦多', en: 'El Salvador' },
  { code: 'GQ', flag: '🇬🇶', zh: '赤道几内亚', en: 'Equatorial Guinea' },
  { code: 'ER', flag: '🇪🇷', zh: '厄立特里亚', en: 'Eritrea' },
  { code: 'EE', flag: '🇪🇪', zh: '爱沙尼亚', en: 'Estonia', cities: [{ zh: '塔林', en: 'Tallinn' }] },
  { code: 'SZ', flag: '🇸🇿', zh: '斯威士兰', en: 'Eswatini' },
  { code: 'ET', flag: '🇪🇹', zh: '埃塞俄比亚', en: 'Ethiopia' },
  { code: 'FJ', flag: '🇫🇯', zh: '斐济', en: 'Fiji' },
  { code: 'FI', flag: '🇫🇮', zh: '芬兰', en: 'Finland', cities: [{ zh: '赫尔辛基', en: 'Helsinki' }] },
  { code: 'GA', flag: '🇬🇦', zh: '加蓬', en: 'Gabon' },
  { code: 'GM', flag: '🇬🇲', zh: '冈比亚', en: 'Gambia' },
  { code: 'GE', flag: '🇬🇪', zh: '格鲁吉亚', en: 'Georgia' },
  { code: 'GH', flag: '🇬🇭', zh: '加纳', en: 'Ghana' },
  { code: 'GR', flag: '🇬🇷', zh: '希腊', en: 'Greece', cities: [{ zh: '雅典', en: 'Athens' }] },
  { code: 'GD', flag: '🇬🇩', zh: '格林纳达', en: 'Grenada' },
  { code: 'GT', flag: '🇬🇹', zh: '危地马拉', en: 'Guatemala' },
  { code: 'GN', flag: '🇬🇳', zh: '几内亚', en: 'Guinea' },
  { code: 'GW', flag: '🇬🇼', zh: '几内亚比绍', en: 'Guinea-Bissau' },
  { code: 'GY', flag: '🇬🇾', zh: '圭亚那', en: 'Guyana' },
  { code: 'HT', flag: '🇭🇹', zh: '海地', en: 'Haiti' },
  { code: 'HN', flag: '🇭🇳', zh: '洪都拉斯', en: 'Honduras' },
  { code: 'HU', flag: '🇭🇺', zh: '匈牙利', en: 'Hungary', cities: [{ zh: '布达佩斯', en: 'Budapest' }] },
  { code: 'IS', flag: '🇮🇸', zh: '冰岛', en: 'Iceland', cities: [{ zh: '雷克雅未克', en: 'Reykjavik' }] },
  { code: 'IR', flag: '🇮🇷', zh: '伊朗', en: 'Iran' },
  { code: 'IQ', flag: '🇮🇶', zh: '伊拉克', en: 'Iraq' },
  { code: 'IE', flag: '🇮🇪', zh: '爱尔兰', en: 'Ireland', cities: [{ zh: '都柏林', en: 'Dublin' }] },
  { code: 'IL', flag: '🇮🇱', zh: '以色列', en: 'Israel', cities: [{ zh: '特拉维夫', en: 'Tel Aviv' }] },
  { code: 'IT', flag: '🇮🇹', zh: '意大利', en: 'Italy', cities: [{ zh: '米兰', en: 'Milan' }, { zh: '罗马', en: 'Rome' }] },
  { code: 'JM', flag: '🇯🇲', zh: '牙买加', en: 'Jamaica' },
  { code: 'JO', flag: '🇯🇴', zh: '约旦', en: 'Jordan' },
  { code: 'KZ', flag: '🇰🇿', zh: '哈萨克斯坦', en: 'Kazakhstan', cities: [{ zh: '阿拉木图', en: 'Almaty' }] },
  { code: 'KE', flag: '🇰🇪', zh: '肯尼亚', en: 'Kenya' },
  { code: 'KI', flag: '🇰🇮', zh: '基里巴斯', en: 'Kiribati' },
  { code: 'KP', flag: '🇰🇵', zh: '朝鲜', en: 'North Korea' },
  { code: 'KW', flag: '🇰🇼', zh: '科威特', en: 'Kuwait' },
  { code: 'KG', flag: '🇰🇬', zh: '吉尔吉斯斯坦', en: 'Kyrgyzstan' },
  { code: 'LA', flag: '🇱🇦', zh: '老挝', en: 'Laos' },
  { code: 'LV', flag: '🇱🇻', zh: '拉脱维亚', en: 'Latvia', cities: [{ zh: '里加', en: 'Riga' }] },
  { code: 'LB', flag: '🇱🇧', zh: '黎巴嫩', en: 'Lebanon' },
  { code: 'LS', flag: '🇱🇸', zh: '莱索托', en: 'Lesotho' },
  { code: 'LR', flag: '🇱🇷', zh: '利比里亚', en: 'Liberia' },
  { code: 'LY', flag: '🇱🇾', zh: '利比亚', en: 'Libya' },
  { code: 'LI', flag: '🇱🇮', zh: '列支敦士登', en: 'Liechtenstein' },
  { code: 'LT', flag: '🇱🇹', zh: '立陶宛', en: 'Lithuania', cities: [{ zh: '维尔纽斯', en: 'Vilnius' }] },
  { code: 'LU', flag: '🇱🇺', zh: '卢森堡', en: 'Luxembourg' },
  { code: 'MO', flag: '🇲🇴', zh: '澳门', en: 'Macau', cities: [{ zh: '澳门', en: 'Macau' }] },
  { code: 'MG', flag: '🇲🇬', zh: '马达加斯加', en: 'Madagascar' },
  { code: 'MW', flag: '🇲🇼', zh: '马拉维', en: 'Malawi' },
  { code: 'MV', flag: '🇲🇻', zh: '马尔代夫', en: 'Maldives' },
  { code: 'ML', flag: '🇲🇱', zh: '马里', en: 'Mali' },
  { code: 'MT', flag: '🇲🇹', zh: '马耳他', en: 'Malta' },
  { code: 'MH', flag: '🇲🇭', zh: '马绍尔群岛', en: 'Marshall Islands' },
  { code: 'MR', flag: '🇲🇷', zh: '毛里塔尼亚', en: 'Mauritania' },
  { code: 'MU', flag: '🇲🇺', zh: '毛里求斯', en: 'Mauritius' },
  { code: 'MX', flag: '🇲🇽', zh: '墨西哥', en: 'Mexico', cities: [{ zh: '墨西哥城', en: 'Mexico City' }] },
  { code: 'FM', flag: '🇫🇲', zh: '密克罗尼西亚', en: 'Micronesia' },
  { code: 'MD', flag: '🇲🇩', zh: '摩尔多瓦', en: 'Moldova' },
  { code: 'MC', flag: '🇲🇨', zh: '摩纳哥', en: 'Monaco' },
  { code: 'MN', flag: '🇲🇳', zh: '蒙古', en: 'Mongolia' },
  { code: 'ME', flag: '🇲🇪', zh: '黑山', en: 'Montenegro' },
  { code: 'MA', flag: '🇲🇦', zh: '摩洛哥', en: 'Morocco' },
  { code: 'MZ', flag: '🇲🇿', zh: '莫桑比克', en: 'Mozambique' },
  { code: 'MM', flag: '🇲🇲', zh: '缅甸', en: 'Myanmar' },
  { code: 'NA', flag: '🇳🇦', zh: '纳米比亚', en: 'Namibia' },
  { code: 'NR', flag: '🇳🇷', zh: '瑙鲁', en: 'Nauru' },
  { code: 'NP', flag: '🇳🇵', zh: '尼泊尔', en: 'Nepal' },
  { code: 'NZ', flag: '🇳🇿', zh: '新西兰', en: 'New Zealand', cities: [{ zh: '奥克兰', en: 'Auckland' }] },
  { code: 'NI', flag: '🇳🇮', zh: '尼加拉瓜', en: 'Nicaragua' },
  { code: 'NE', flag: '🇳🇪', zh: '尼日尔', en: 'Niger' },
  { code: 'NG', flag: '🇳🇬', zh: '尼日利亚', en: 'Nigeria', cities: [{ zh: '拉各斯', en: 'Lagos' }] },
  { code: 'MK', flag: '🇲🇰', zh: '北马其顿', en: 'North Macedonia' },
  { code: 'NO', flag: '🇳🇴', zh: '挪威', en: 'Norway', cities: [{ zh: '奥斯陆', en: 'Oslo' }] },
  { code: 'OM', flag: '🇴🇲', zh: '阿曼', en: 'Oman' },
  { code: 'PK', flag: '🇵🇰', zh: '巴基斯坦', en: 'Pakistan' },
  { code: 'PW', flag: '🇵🇼', zh: '帕劳', en: 'Palau' },
  { code: 'PS', flag: '🇵🇸', zh: '巴勒斯坦', en: 'Palestine' },
  { code: 'PA', flag: '🇵🇦', zh: '巴拿马', en: 'Panama' },
  { code: 'PG', flag: '🇵🇬', zh: '巴布亚新几内亚', en: 'Papua New Guinea' },
  { code: 'PY', flag: '🇵🇾', zh: '巴拉圭', en: 'Paraguay' },
  { code: 'PE', flag: '🇵🇪', zh: '秘鲁', en: 'Peru' },
  { code: 'PL', flag: '🇵🇱', zh: '波兰', en: 'Poland', cities: [{ zh: '华沙', en: 'Warsaw' }] },
  { code: 'PT', flag: '🇵🇹', zh: '葡萄牙', en: 'Portugal', cities: [{ zh: '里斯本', en: 'Lisbon' }] },
  { code: 'QA', flag: '🇶🇦', zh: '卡塔尔', en: 'Qatar' },
  { code: 'RO', flag: '🇷🇴', zh: '罗马尼亚', en: 'Romania', cities: [{ zh: '布加勒斯特', en: 'Bucharest' }] },
  { code: 'RW', flag: '🇷🇼', zh: '卢旺达', en: 'Rwanda' },
  { code: 'KN', flag: '🇰🇳', zh: '圣基茨和尼维斯', en: 'Saint Kitts and Nevis' },
  { code: 'LC', flag: '🇱🇨', zh: '圣卢西亚', en: 'Saint Lucia' },
  { code: 'VC', flag: '🇻🇨', zh: '圣文森特和格林纳丁斯', en: 'Saint Vincent and the Grenadines' },
  { code: 'WS', flag: '🇼🇸', zh: '萨摩亚', en: 'Samoa' },
  { code: 'SM', flag: '🇸🇲', zh: '圣马力诺', en: 'San Marino' },
  { code: 'ST', flag: '🇸🇹', zh: '圣多美和普林西比', en: 'Sao Tome and Principe' },
  { code: 'SA', flag: '🇸🇦', zh: '沙特阿拉伯', en: 'Saudi Arabia', cities: [{ zh: '利雅得', en: 'Riyadh' }] },
  { code: 'SN', flag: '🇸🇳', zh: '塞内加尔', en: 'Senegal' },
  { code: 'RS', flag: '🇷🇸', zh: '塞尔维亚', en: 'Serbia' },
  { code: 'SC', flag: '🇸🇨', zh: '塞舌尔', en: 'Seychelles' },
  { code: 'SL', flag: '🇸🇱', zh: '塞拉利昂', en: 'Sierra Leone' },
  { code: 'SK', flag: '🇸🇰', zh: '斯洛伐克', en: 'Slovakia' },
  { code: 'SI', flag: '🇸🇮', zh: '斯洛文尼亚', en: 'Slovenia' },
  { code: 'SB', flag: '🇸🇧', zh: '所罗门群岛', en: 'Solomon Islands' },
  { code: 'SO', flag: '🇸🇴', zh: '索马里', en: 'Somalia' },
  { code: 'SS', flag: '🇸🇸', zh: '南苏丹', en: 'South Sudan' },
  { code: 'ES', flag: '🇪🇸', zh: '西班牙', en: 'Spain', cities: [{ zh: '马德里', en: 'Madrid' }, { zh: '巴塞罗那', en: 'Barcelona' }] },
  { code: 'LK', flag: '🇱🇰', zh: '斯里兰卡', en: 'Sri Lanka' },
  { code: 'SD', flag: '🇸🇩', zh: '苏丹', en: 'Sudan' },
  { code: 'SR', flag: '🇸🇷', zh: '苏里南', en: 'Suriname' },
  { code: 'SE', flag: '🇸🇪', zh: '瑞典', en: 'Sweden', cities: [{ zh: '斯德哥尔摩', en: 'Stockholm' }] },
  { code: 'CH', flag: '🇨🇭', zh: '瑞士', en: 'Switzerland', cities: [{ zh: '苏黎世', en: 'Zurich' }, { zh: '日内瓦', en: 'Geneva' }] },
  { code: 'SY', flag: '🇸🇾', zh: '叙利亚', en: 'Syria' },
  { code: 'TJ', flag: '🇹🇯', zh: '塔吉克斯坦', en: 'Tajikistan' },
  { code: 'TZ', flag: '🇹🇿', zh: '坦桑尼亚', en: 'Tanzania' },
  { code: 'TL', flag: '🇹🇱', zh: '东帝汶', en: 'Timor-Leste' },
  { code: 'TG', flag: '🇹🇬', zh: '多哥', en: 'Togo' },
  { code: 'TO', flag: '🇹🇴', zh: '汤加', en: 'Tonga' },
  { code: 'TT', flag: '🇹🇹', zh: '特立尼达和多巴哥', en: 'Trinidad and Tobago' },
  { code: 'TN', flag: '🇹🇳', zh: '突尼斯', en: 'Tunisia' },
  { code: 'TM', flag: '🇹🇲', zh: '土库曼斯坦', en: 'Turkmenistan' },
  { code: 'TV', flag: '🇹🇻', zh: '图瓦卢', en: 'Tuvalu' },
  { code: 'UG', flag: '🇺🇬', zh: '乌干达', en: 'Uganda' },
  { code: 'UA', flag: '🇺🇦', zh: '乌克兰', en: 'Ukraine', cities: [{ zh: '基辅', en: 'Kyiv' }] },
  { code: 'UY', flag: '🇺🇾', zh: '乌拉圭', en: 'Uruguay' },
  { code: 'UZ', flag: '🇺🇿', zh: '乌兹别克斯坦', en: 'Uzbekistan' },
  { code: 'VU', flag: '🇻🇺', zh: '瓦努阿图', en: 'Vanuatu' },
  { code: 'VA', flag: '🇻🇦', zh: '梵蒂冈', en: 'Vatican City' },
  { code: 'VE', flag: '🇻🇪', zh: '委内瑞拉', en: 'Venezuela' },
  { code: 'YE', flag: '🇾🇪', zh: '也门', en: 'Yemen' },
  { code: 'ZM', flag: '🇿🇲', zh: '赞比亚', en: 'Zambia' },
  { code: 'ZW', flag: '🇿🇼', zh: '津巴布韦', en: 'Zimbabwe' },
]

// Common VPS providers (easy to add/remove here).
export const PROVIDER_PRESETS: string[] = [
  '搬瓦工 BandwagonHost',
  'DMIT',
  'LisaHost',
  'Vultr',
  'DigitalOcean',
  'Linode/Akamai',
  'Hetzner',
  'Contabo',
  'RackNerd',
  'CloudCone',
  'LightNode',
  'HostDare',
  'HostEons',
  'BageVM',
  'TNAHosting',
  'InterServer',
  'Jtti',
  '阿里云',
  '腾讯云',
  '华为云',
  '火山引擎',
  'AWS',
  'Google Cloud',
  'Azure',
  'Oracle Cloud',
  'OVH',
  'Scaleway',
  'UpCloud',
  'Kamatera',
  'GreenCloud',
  'HostHatch',
  'BuyVM',
  'Inception Hosting',
  'AlphaVPS',
  'WebHorizon',
  'ZoroCloud',
  'TY云科技',
  '云悠',
  'ACCK',
  'MKCloud',
  'SideCloud',
  'PingziCloud',
  'CloudSides',
  '学长VPS',
]

const CUSTOM_PROVIDERS_KEY = 'nodvanta.customProviders'

export function loadCustomProviders(): string[] {
  try {
    const raw = localStorage.getItem(CUSTOM_PROVIDERS_KEY)
    if (!raw) return []
    const arr = JSON.parse(raw)
    if (!Array.isArray(arr)) return []
    return arr.filter((x): x is string => typeof x === 'string' && x.trim().length > 0)
  } catch {
    return []
  }
}

export function rememberCustomProvider(name: string): void {
  const trimmed = name.trim()
  if (!trimmed) return
  const presetLower = new Set(PROVIDER_PRESETS.map((p) => p.toLowerCase()))
  if (presetLower.has(trimmed.toLowerCase())) return
  const existing = loadCustomProviders()
  if (existing.some((p) => p.toLowerCase() === trimmed.toLowerCase())) return
  const next = [trimmed, ...existing].slice(0, 50)
  try {
    localStorage.setItem(CUSTOM_PROVIDERS_KEY, JSON.stringify(next))
  } catch {
    // ignore storage quota failures
  }
}

export function getAllProviderOptions(): string[] {
  const custom = loadCustomProviders()
  const seen = new Set<string>()
  const out: string[] = []
  for (const item of [...custom, ...PROVIDER_PRESETS]) {
    const k = item.toLowerCase()
    if (!seen.has(k)) {
      seen.add(k)
      out.push(item)
    }
  }
  return out
}

export function findRegionPreset(query: string): RegionPreset | undefined {
  const q = query.trim().toLowerCase()
  if (!q) return undefined
  // Direct code / exact zh / exact en
  const exact = REGION_PRESETS.find(
    (r) => r.code.toLowerCase() === q || r.zh.toLowerCase() === q || r.en.toLowerCase() === q,
  )
  if (exact) return exact
  // Match city names inside preset
  const byCity = REGION_PRESETS.find((r) =>
    (r.cities || []).some((c) => c.zh.toLowerCase() === q || c.en.toLowerCase() === q),
  )
  if (byCity) return byCity
  // Substring match for legacy plain-text values (e.g. "东京JP", "香港机", "Tokyo")
  return REGION_PRESETS.find(
    (r) =>
      q.includes(r.zh.toLowerCase()) ||
      (r.en.length >= 4 && q.includes(r.en.toLowerCase())) ||
      (r.cities || []).some((c) => q.includes(c.zh.toLowerCase()) || (c.en.length >= 4 && q.includes(c.en.toLowerCase()))),
  )
}

export function parseRegionValue(raw: string): { country: string; city: string; preset?: RegionPreset } {
  const trimmed = (raw || '').trim()
  if (!trimmed) return { country: '', city: '' }
  const sepIdx = trimmed.indexOf('·')
  if (sepIdx !== -1) {
    const left = trimmed.slice(0, sepIdx).trim()
    const right = trimmed.slice(sepIdx + 1).trim()
    const preset = findRegionPreset(left) || findRegionPreset(right)
    return { country: preset ? preset.zh : left, city: right, preset }
  }
  const preset = findRegionPreset(trimmed)
  if (preset) {
    const matchedCity = (preset.cities || []).find(
      (c) => c.zh.toLowerCase() === trimmed.toLowerCase() || c.en.toLowerCase() === trimmed.toLowerCase(),
    )
    if (matchedCity) {
      return { country: preset.zh, city: matchedCity.zh, preset }
    }
    return { country: preset.zh, city: '', preset }
  }
  // Legacy plain text preserved verbatim
  return { country: trimmed, city: '' }
}

export function formatRegionValue(country: string, city: string): string {
  const c = country.trim()
  const ct = city.trim()
  if (c && ct) return `${c} · ${ct}`
  return c || ct
}

export function formatRegionDisplay(raw: string | null | undefined, compact = true): string {
  const trimmed = (raw || '').trim()
  if (!trimmed) return ''
  const parsed = parseRegionValue(trimmed)
  if (parsed.preset) {
    if (compact) {
      const label = parsed.city || parsed.preset.zh
      return `${parsed.preset.flag} ${label}`
    }
    return parsed.city ? `${parsed.preset.flag} ${parsed.preset.zh} · ${parsed.city}` : `${parsed.preset.flag} ${parsed.preset.zh}`
  }
  return trimmed
}
