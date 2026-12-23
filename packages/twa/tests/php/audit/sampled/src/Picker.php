<?php

declare(strict_types=1);

namespace Example\Sampled;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Picker
{
    #[ActivityMethod]
    public function pick(): Digit;
}
