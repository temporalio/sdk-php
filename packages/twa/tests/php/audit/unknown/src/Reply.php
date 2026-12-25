<?php

declare(strict_types=1);

namespace Example\Unknown;

final class Reply
{
    private const LOST = ['broken', 'gone'];

    public string $state;

    public function isLost(): bool
    {
        return \in_array($this->state, self::LOST, true);
    }
}
