<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Checker
{
    #[ActivityMethod]
    public function level(): int;

    #[ActivityMethod]
    public function status(): string;

    /** @return list<string> */
    #[ActivityMethod]
    public function names(): array;

    #[ActivityMethod]
    public function rows(): array;

    #[ActivityMethod]
    public function high(): int;

    #[ActivityMethod]
    public function paid(): int;

    #[ActivityMethod]
    public function alarm(): int;

    #[ActivityMethod]
    public function vip(): int;
}
