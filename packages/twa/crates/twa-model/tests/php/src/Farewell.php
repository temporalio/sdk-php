<?php

namespace Example;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Farewell
{
    #[ActivityMethod('leave')]
    public function greet(string $name): string;
}
