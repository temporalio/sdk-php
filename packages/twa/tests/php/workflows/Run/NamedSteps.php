<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface NamedSteps
{
    public const LIMIT = 9;

    #[ActivityMethod('finish')]
    public function finish(string $id, int $count, bool $failed = false, int $limit = self::LIMIT): bool;
}
