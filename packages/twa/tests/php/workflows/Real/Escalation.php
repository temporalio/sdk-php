<?php

declare(strict_types=1);

namespace App\Real;

enum Escalation: string
{
    case Notify = 'notify';
    case Reject = 'reject';
}
