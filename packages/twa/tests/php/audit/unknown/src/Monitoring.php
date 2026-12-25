<?php

declare(strict_types=1);

namespace Example\Unknown;

use Temporal\Activity\ActivityInterface;

#[ActivityInterface]
interface Monitoring
{
    public function state(): string;

    /**
     * @return array{state: string}
     */
    public function shape(): array;

    public function map(): array;

    public function reply(): Reply;

    public function optional(): ?string;
}
