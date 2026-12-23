<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Counter
{
    #[ActivityMethod]
    public function count(): int;

    #[ActivityMethod]
    public function none(): int;

    #[ActivityMethod]
    public function some(): int;
}
