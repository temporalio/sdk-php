<?php

declare(strict_types=1);

namespace App\Unsupported;

final class Released
{
    public function __destruct()
    {
        throw new \LogicException('released');
    }
}
