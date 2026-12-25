<?php

declare(strict_types=1);

namespace Example\Pairs;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Office
{
    #[ActivityMethod]
    public function roster(): Roster;

    /** @return list<string> */
    #[ActivityMethod]
    public function readers(): array;

    #[ActivityMethod]
    public function send(string $reader): void;
}
