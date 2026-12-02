<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\App\Runtime;

interface RoadRunnerOptionsProvider
{
    /**
     * @return list<non-empty-string>
     */
    public static function roadRunnerOptions(): array;
}
