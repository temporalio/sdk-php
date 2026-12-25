<?php

namespace Example;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Greeting
{
    #[ActivityMethod('greet')]
    public function greet(string $name): string;

    #[ActivityMethod('apologize')]
    public function apologize(string $name): string;
}
