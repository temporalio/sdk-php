<?php

declare(strict_types=1);

namespace App\Lint;

abstract class MethodBase
{
    protected const NAME = 'clock';

    protected function dispatch(): int
    {
        $method = static::NAME;
        return $this->$method();
    }

    protected function clock(): int
    {
        return time();
    }

    protected function fixed(): int
    {
        return 0;
    }
}
