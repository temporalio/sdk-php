<?php

declare(strict_types=1);

namespace Example\Names;

enum Action: string
{
    case Pay = 'pay';
    case Refuse = 'refuse';
}
