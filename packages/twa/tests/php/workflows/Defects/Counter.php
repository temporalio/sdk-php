<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Counter
{
    #[ActivityMethod('count')]
    public function count(): int;

    #[ActivityMethod('record')]
    public function record(array $values): void;
}
