<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Framework;

use PHPUnit\Framework\Attributes\After;
use PHPUnit\Framework\Attributes\Before;
use Temporal\Worker\FeatureFlags;

trait RestoresFeatureFlags
{
    private array $featureFlagsBackup = [];

    #[Before]
    protected function backupFeatureFlags(): void
    {
        $this->featureFlagsBackup = (new \ReflectionClass(FeatureFlags::class))->getStaticProperties();
    }

    #[After]
    protected function restoreFeatureFlags(): void
    {
        foreach ($this->featureFlagsBackup as $name => $value) {
            FeatureFlags::$$name = $value;
        }
    }
}
