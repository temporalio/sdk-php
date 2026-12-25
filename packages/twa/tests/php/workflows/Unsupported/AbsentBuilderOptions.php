<?php

declare(strict_types=1);

namespace App\Unsupported;

use Absent\Package\ActivityBuilder;

final class AbsentBuilderOptions
{
    public static function make(): ActivityBuilder
    {
        return ActivityBuilder::create();
    }
}
