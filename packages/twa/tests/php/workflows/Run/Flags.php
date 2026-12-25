<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityInterface;

#[ActivityInterface]
interface Flags
{
    public function on(): true;

    public function off(): false;
}
