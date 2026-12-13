<?php

declare(strict_types=1);

namespace Unit\Worker\Transport;

use RoadRunner\VersionChecker\Version\ComparatorInterface;
use RoadRunner\VersionChecker\Version\InstalledInterface;
use RoadRunner\VersionChecker\Version\RequiredInterface;
use RoadRunner\VersionChecker\VersionChecker;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Transport\RoadRunner;
use Temporal\Worker\Transport\RoadRunnerVersionChecker;

#[\Testo\Filter\Group('unit')]
final class RoadRunnerTestCase extends AbstractUnit
{
    #[\Testo\Test]
    public function testCreateShouldCallVersionCheck(): void
    {
        $installed = \JMac\Testing\Double::for(InstalledInterface::class);
        $installed->expects('getInstalledVersion')->times(1)->returns('2023.1.0');

        $required = \JMac\Testing\Double::for(RequiredInterface::class);
        $required->expects('getRequiredVersion')->times(1)->returns('2023.1.0');

        $comparator = \JMac\Testing\Double::for(ComparatorInterface::class);
        $comparator->expects('greaterThan')->times(1)->with('2023.1.0', '2023.1.0', \JMac\Testing\Matching\Argument::remaining())->returns(true);

        $checker = new RoadRunnerVersionChecker(checker: new VersionChecker(
            installedVersion: $installed,
            requiredVersion: $required,
            comparator: $comparator
        ));

        RoadRunner::create(versionChecker: $checker);

        \ob_get_clean();
    }
}
