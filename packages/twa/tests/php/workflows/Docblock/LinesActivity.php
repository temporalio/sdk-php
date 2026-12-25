<?php

declare(strict_types=1);

namespace App\Docblock;

use Temporal\Activity\ActivityInterface;

#[ActivityInterface]
interface LinesActivity
{
    public function listed(Listed $request): void;

    public function keyed(Keyed $request): void;

    public function optional(Optional $request): void;

    public function load(): Listed;
}
