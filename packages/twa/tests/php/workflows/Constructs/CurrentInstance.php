<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;

final class CurrentInstance
{
    public static function rename(string $name): void
    {
        Workflow::getInstance()->name = $name;
    }
}
